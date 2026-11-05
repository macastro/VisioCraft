//! Colour tokens and fonts (from WordCraft's `theme.rs`, see ORIGIN.md): widgets never hard-code
//! colours; they read [`Tokens`].

use egui::{Color32, FontId};

/// VisioCraft's app colour (a teal-blue of our own, distinct from the other Craft apps).
pub const APP_COLOR: Color32 = Color32::from_rgb(0x1F, 0x6F, 0x8B);
pub const APP_INK: Color32 = Color32::from_rgb(0x17, 0x58, 0x6E);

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
}

impl Tokens {
    pub fn light() -> Self {
        Tokens {
            dark: false,
            ribbon: Color32::from_rgb(0xF9, 0xF9, 0xF9),
            tab_strip: Color32::from_rgb(0xF0, 0xF0, 0xF0),
            canvas: Color32::from_rgb(0xE6, 0xE6, 0xE6),
            panel: Color32::from_rgb(0xFA, 0xFA, 0xFA),
            border: Color32::from_rgb(0xE1, 0xE1, 0xE1),
            text: Color32::from_rgb(0x24, 0x24, 0x24),
            text_dim: Color32::from_rgb(0x61, 0x61, 0x61),
            text_disabled: Color32::from_rgb(0xA8, 0xA8, 0xA8),
            icon: Color32::from_rgb(0x42, 0x42, 0x42),
            hover: Color32::from_rgb(0xE6, 0xE6, 0xE6),
            pressed: Color32::from_rgb(0xD6, 0xD6, 0xD6),
            checked: Color32::from_rgb(0xD6, 0xEA, 0xF0),
            accent: APP_COLOR,
            accent_text: APP_INK,
            on_accent: Color32::WHITE,
            group_label: Color32::from_rgb(0x70, 0x70, 0x70),
            status_bar: Color32::from_rgb(0xF0, 0xF0, 0xF0),
            selection: Color32::from_rgb(0x1F, 0x6F, 0x8B),
            page_shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 0x22),
            handle: Color32::WHITE,
            guide: Color32::from_rgb(0xC0, 0x28, 0x8C),
            grid: Color32::from_rgba_unmultiplied(0x2F, 0x5D, 0x8A, 0x22),
            glue: Color32::from_rgb(0x2E, 0x8B, 0x57),
            red: Color32::from_rgb(0xD1, 0x3B, 0x3B),
            green: Color32::from_rgb(0x2E, 0x8B, 0x57),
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
            accent: Color32::from_rgb(0x5F, 0xB3, 0xCF),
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
        }
    }

    /// The tokens for the context's current theme.
    pub fn get(ctx: &egui::Context) -> Tokens {
        if ctx.global_style().visuals.dark_mode { Tokens::dark() } else { Tokens::light() }
    }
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
