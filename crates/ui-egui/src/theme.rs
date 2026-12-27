//! Colour tokens and fonts (from WordCraft's `theme.rs`, see ORIGIN.md): widgets never hard-code
//! colours; they read [`Tokens`].

use egui::{Color32, FontId};

/// VisioCraft's app colour (a teal-blue of our own, distinct from the other Craft apps).
pub const APP_COLOR: Color32 = Color32::from_rgb(0x1F, 0x6F, 0x8B);
pub const APP_INK: Color32 = Color32::from_rgb(0x17, 0x58, 0x6E);
/// The accent on the dark theme.
pub const ACCENT_DARK: Color32 = Color32::from_rgb(0x5F, 0xB3, 0xCF);

#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    pub dark: bool,
    pub ribbon: Color32,
    pub tab_strip: Color32,
    pub canvas: Color32,
    pub panel: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_disabled: Color32,
    pub icon: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub checked: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub on_accent: Color32,
    pub group_label: Color32,
    pub status_bar: Color32,
    pub selection: Color32,
    pub page_shadow: Color32,
    pub handle: Color32,
    pub guide: Color32,
    pub grid: Color32,
    pub glue: Color32,
    pub red: Color32,
    pub green: Color32,
    /// The window's title bar, its text, a hovered button on it, and the two colours of its
    /// mandala.
    pub title_bar: Color32,
    pub on_title: Color32,
    pub title_hover: Color32,
    pub mandala: Color32,
    pub mandala_warm: Color32,
    /// The mark of the open tab and of headings.
    pub blue: Color32,
    /// The outline of boxes to write or choose in.
    pub edge: Color32,
    /// The workspace fades from `canvas` (top) to this (bottom).
    pub canvas_low: Color32,
}

impl Tokens {
    pub fn light() -> Self {
        Tokens {
            dark: false,
            ribbon: Color32::WHITE,
            tab_strip: Color32::from_rgb(0xE8, 0xEA, 0xEE),
            canvas: Color32::from_rgb(0xE4, 0xE8, 0xEF),
            panel: Color32::from_rgb(0xF3, 0xF4, 0xF6),
            border: Color32::from_rgb(0xD9, 0xDB, 0xDF),
            text: Color32::from_rgb(0x24, 0x24, 0x24),
            text_dim: Color32::from_rgb(0x61, 0x61, 0x61),
            text_disabled: Color32::from_rgb(0xA8, 0xA8, 0xA8),
            icon: Color32::from_rgb(0x42, 0x42, 0x42),
            hover: Color32::from_rgb(0xE9, 0xEB, 0xEE),
            pressed: Color32::from_rgb(0xD6, 0xD6, 0xD6),
            checked: Color32::from_rgb(0xD6, 0xEA, 0xF0),
            accent: APP_COLOR,
            accent_text: APP_INK,
            on_accent: Color32::WHITE,
            group_label: Color32::from_rgb(0x4A, 0x4A, 0x4A),
            status_bar: Color32::from_rgb(0xF3, 0xF4, 0xF6),
            selection: Color32::from_rgb(0x1F, 0x6F, 0x8B),
            page_shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 0x22),
            handle: Color32::WHITE,
            guide: Color32::from_rgb(0xC0, 0x28, 0x8C),
            grid: Color32::from_rgba_unmultiplied(0x2F, 0x5D, 0x8A, 0x22),
            glue: Color32::from_rgb(0x2E, 0x8B, 0x57),
            red: Color32::from_rgb(0xD1, 0x3B, 0x3B),
            green: Color32::from_rgb(0x2E, 0x8B, 0x57),
            title_bar: APP_INK,
            on_title: Color32::WHITE,
            title_hover: Color32::from_rgb(0x2C, 0x7A, 0x95),
            mandala: Color32::from_rgb(0x8F, 0xDC, 0xEE),
            mandala_warm: Color32::from_rgb(0xFF, 0xC9, 0x8A),
            blue: Color32::from_rgb(0x1D, 0x55, 0xA8),
            edge: Color32::from_rgb(0x7A, 0x7E, 0x85),
            canvas_low: Color32::from_rgb(0xDF, 0xF0, 0xEC),
        }
    }

    pub fn dark() -> Self {
        Tokens {
            dark: true,
            ribbon: Color32::from_rgb(0x29, 0x29, 0x29),
            tab_strip: Color32::from_rgb(0x1F, 0x1F, 0x1F),
            canvas: Color32::from_rgb(0x14, 0x14, 0x14),
            panel: Color32::from_rgb(0x26, 0x26, 0x26),
            border: Color32::from_rgb(0x3A, 0x3A, 0x3A),
            text: Color32::from_rgb(0xEE, 0xEE, 0xEE),
            text_dim: Color32::from_rgb(0xC8, 0xC8, 0xC8),
            text_disabled: Color32::from_rgb(0x6A, 0x6A, 0x6A),
            icon: Color32::from_rgb(0xDD, 0xDD, 0xDD),
            hover: Color32::from_rgb(0x3D, 0x3D, 0x3D),
            pressed: Color32::from_rgb(0x4A, 0x4A, 0x4A),
            checked: Color32::from_rgb(0x1E, 0x40, 0x4C),
            accent: ACCENT_DARK,
            accent_text: Color32::from_rgb(0x8A, 0xCB, 0xE0),
            on_accent: Color32::from_rgb(0x0B, 0x1E, 0x25),
            group_label: Color32::from_rgb(0xA0, 0xA0, 0xA0),
            status_bar: Color32::from_rgb(0x1F, 0x1F, 0x1F),
            selection: Color32::from_rgb(0x5F, 0xB3, 0xCF),
            page_shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 0x60),
            handle: Color32::from_rgb(0xF2, 0xF2, 0xF2),
            guide: Color32::from_rgb(0xE0, 0x4C, 0xB0),
            grid: Color32::from_rgba_unmultiplied(0x2F, 0x5D, 0x8A, 0x30),
            glue: Color32::from_rgb(0x5B, 0xC0, 0x8A),
            red: Color32::from_rgb(0xE5, 0x78, 0x6B),
            green: Color32::from_rgb(0x6F, 0xBF, 0x73),
            title_bar: Color32::from_rgb(0x10, 0x2F, 0x3B),
            on_title: Color32::from_rgb(0xEE, 0xEE, 0xEE),
            title_hover: Color32::from_rgb(0x1E, 0x4B, 0x5C),
            mandala: Color32::from_rgb(0x5F, 0xB3, 0xCF),
            mandala_warm: Color32::from_rgb(0xE0, 0xA3, 0x62),
            blue: Color32::from_rgb(0x7F, 0xB2, 0xF0),
            edge: Color32::from_rgb(0x80, 0x84, 0x8A),
            canvas_low: Color32::from_rgb(0x17, 0x22, 0x21),
        }
    }

    /// The tokens for the context's current theme.
    pub fn get(ctx: &egui::Context) -> Tokens {
        if ctx.global_style().visuals.dark_mode { Tokens::dark() } else { Tokens::light() }
    }
}

/// The theme for the whole window: egui's own widgets in the application's colours. Fixed, not
/// following the system's theme, so a light system never shows light panes under a dark ribbon.
pub fn apply(ctx: &egui::Context, dark: bool) {
    let t = if dark { Tokens::dark() } else { Tokens::light() };
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = t.panel;
    v.window_fill = t.ribbon;
    v.selection.bg_fill = t.accent.gamma_multiply(if dark { 0.45 } else { 0.28 });
    v.selection.stroke.color = if dark { t.text } else { t.accent_text };
    v.hyperlink_color = t.accent_text;
    // Fields and boxes show where they are.
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, t.edge.gamma_multiply(0.6));
    let theme = if dark { egui::Theme::Dark } else { egui::Theme::Light };
    ctx.set_visuals_of(theme, v);
    ctx.set_theme(theme);
}

/// Fonts of the computer (the system's own in front on Windows), for the characters the
/// built-in one lacks (arrows and
/// symbols in an assistant's answer): without them those show as boxes. Nothing is shipped.
const TITLES: &str = "titles";

/// The font of a title: half bold when it is installed (asking for a family that is not there
/// would stop the program).
pub fn title(ctx: &egui::Context, size: f32) -> FontId {
    let family = egui::FontFamily::Name(TITLES.into());
    if ctx.fonts(|f| f.definitions().families.contains_key(&family)) { FontId::new(size, family) } else { regular(size) }
}

pub fn install_fallbacks(ctx: &egui::Context) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::{Arc, OnceLock};
        static DEFS: OnceLock<Option<egui::FontDefinitions>> = OnceLock::new();
        let defs = DEFS.get_or_init(|| {
            let win = std::env::var("WINDIR").map(|w| format!("{w}/Fonts/")).unwrap_or_default();
            let files = [
                format!("{win}seguisym.ttf"),
                format!("{win}segoeui.ttf"),
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf".to_string(),
                "/System/Library/Fonts/Apple Symbols.ttf".to_string(),
            ];
            let mut d = egui::FontDefinitions::default();
            let mut any = false;
            for f in files {
                let Ok(bytes) = std::fs::read(&f) else { continue };
                d.font_data.insert(f.clone(), Arc::new(egui::FontData::from_owned(bytes)));
                // On Windows the window reads like the rest of the system.
                if f.ends_with("segoeui.ttf") {
                    d.families.entry(egui::FontFamily::Proportional).or_default().insert(0, f.clone());
                }
                for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                    d.families.entry(fam).or_default().push(f.clone());
                }
                any = true;
            }
            // Titles, where the system has the weight.
            let bold = format!("{win}seguisb.ttf");
            if let Ok(bytes) = std::fs::read(&bold) {
                d.font_data.insert(bold.clone(), Arc::new(egui::FontData::from_owned(bytes)));
                let mut list = vec![bold];
                list.extend(d.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default());
                d.families.insert(egui::FontFamily::Name(TITLES.into()), list);
            }
            any.then_some(d)
        });
        if let Some(d) = defs {
            ctx.set_fonts(d.clone());
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = ctx;
}

pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}
pub fn medium(size: f32) -> FontId {
    FontId::proportional(size)
}
pub fn semibold(size: f32) -> FontId {
    FontId::proportional(size)
}
