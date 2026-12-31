//! The five themes of the original app: colours, font, wallpaper and artwork.

use egui::{Color32, CornerRadius, FontFamily, Stroke};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize, Debug)]
pub enum Theme {
    #[default]
    Default,
    Anime,
    Football,
    Bleach,
    Winter,
}

pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub line: Color32,
    pub button: Color32,
    pub accent: Color32,
    /// Fill of selected buttons, and the text on it.
    pub primary: Color32,
    pub primary_ink: Color32,
    pub light_square: Color32,
    pub dark_square: Color32,
    /// Menu cards.
    pub glass: Color32,
    pub edge: Color32,
    /// Border drawn round the board.
    pub frame: Option<(f32, Color32)>,
}

/// 0xRRGGBBAA
pub fn hex(v: u32) -> Color32 {
    let [r, g, b, a] = v.to_be_bytes();
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// An image built into the program.
#[macro_export]
macro_rules! asset {
    ($path:expr) => {
        egui::Image::from_bytes(
            concat!("bytes://", $path),
            include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/", $path)),
        )
    };
}

macro_rules! theme_art {
    ($theme:literal, $item:expr) => {
        match $item {
            "free" => asset!(concat!("themes/", $theme, "/free.svg")),
            "bot" => asset!(concat!("themes/", $theme, "/bot.svg")),
            "review" => asset!(concat!("themes/", $theme, "/review.svg")),
            "open" => asset!(concat!("themes/", $theme, "/open.svg")),
            "pass" => asset!(concat!("themes/", $theme, "/pass.svg")),
            "theme" => asset!(concat!("themes/", $theme, "/theme.svg")),
            "quit" => asset!(concat!("themes/", $theme, "/quit.svg")),
            _ => asset!(concat!("themes/", $theme, "/badge.svg")),
        }
    };
}

const TITLE_FONT: &str = "BTitle";

/// Adds the Bleach title font beside egui's own fonts.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let data = egui::FontData::from_static(include_bytes!("../../assets/themes/bleach/title.ttf"));
    fonts.font_data.insert(TITLE_FONT.into(), data.into());
    let mut family = vec![TITLE_FONT.to_string()];
    family.extend(fonts.families[&FontFamily::Proportional].clone());
    fonts.families.insert(FontFamily::Name(TITLE_FONT.into()), family);
    ctx.set_fonts(fonts);
}

impl Theme {
    pub const ALL: [Theme; 5] = [Theme::Default, Theme::Anime, Theme::Football, Theme::Bleach, Theme::Winter];

    pub fn name(self) -> &'static str {
        match self {
            Theme::Default => "Default",
            Theme::Anime => "Anime",
            Theme::Football => "Football",
            Theme::Bleach => "Bleach",
            Theme::Winter => "Winter",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Theme::Default => "Clean black background",
            Theme::Anime => "Neon pink and purple with falling sakura",
            Theme::Football => "Pitch stripes and a green board",
            Theme::Bleach => "Black and crimson with a full wallpaper",
            Theme::Winter => "Night snow, frosted panels and an ice board",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Theme::Default => "",
            Theme::Anime => "Sakura Edition",
            Theme::Football => "Matchday Edition",
            Theme::Bleach => "★  BLEACH EDITION  ★",
            Theme::Winter => "Frost Edition",
        }
    }

    pub fn title_font(self) -> FontFamily {
        match self {
            Theme::Bleach => FontFamily::Name(TITLE_FONT.into()),
            _ => FontFamily::Proportional,
        }
    }

    /// Menu icon for "free", "bot", "review", "open", "pass", "theme", "quit" or "badge".
    pub fn icon(self, item: &str) -> egui::Image<'static> {
        match self {
            Theme::Default => theme_art!("default", item),
            Theme::Anime => theme_art!("anime", item),
            Theme::Football => theme_art!("football", item),
            Theme::Bleach => theme_art!("bleach", item),
            Theme::Winter => theme_art!("winter", item),
        }
    }

    pub fn palette(self) -> Palette {
        // bg, panel, ink, muted, line, button, accent, primary, primary ink, light, dark, glass, edge
        let c: [u32; 13] = match self {
            Theme::Default => [
                0x0d0f11ff, 0x121518ff, 0xeeeeeeff, 0x98a0aaff, 0x2b3037ff, 0x1e2228ff, 0x8fcf5aff,
                0x6fae3fff, 0xffffffff, 0xeeeed2ff, 0x769656ff, 0x171a1ecc, 0x2b3037ff,
            ],
            Theme::Anime => [
                0x1b1035ff, 0x24124ae6, 0xfff1fbff, 0xdcbcf2ff, 0xa65dd8ff, 0x4a2a7aff, 0xff7ac6ff,
                0xff5fa2ff, 0xffffffff, 0xf6e6ffff, 0xa77bdcff, 0x2e1a52b3, 0xc084fc55,
            ],
            Theme::Football => [
                0x0e4d1fff, 0x0b3d19e6, 0xffffffff, 0xd3ebd7ff, 0xffffff55, 0x1f7a35ff, 0xffd23fff,
                0xffd23fff, 0x1b2a00ff, 0xf4f8eaff, 0x3f9a4aff, 0x08300fd9, 0xffffff38,
            ],
            Theme::Bleach => [
                0x14181bff, 0x101216e6, 0xf2f2f3ff, 0xb4b6bdff, 0x4a4d57ff, 0x2a2d35ff, 0xef4650ff,
                0xc4202cff, 0xffffffff, 0xd9d6d0ff, 0x8c2f36ff, 0x1a1c22f2, 0x70737dff,
            ],
            Theme::Winter => [
                0x0b2239ff, 0x0d2945e6, 0xf2f9ffff, 0xadc9e2ff, 0x4d7ca6ff, 0x1d466cff, 0x8fdcffff,
                0x8fdcffff, 0x06243aff, 0xeaf5fcff, 0x6c9fc4ff, 0x133453c7, 0xa9dcff40,
            ],
        };
        let [bg, panel, ink, muted, line, button, accent, primary, primary_ink, light_square, dark_square, glass, edge] =
            c.map(hex);
        Palette {
            bg,
            panel,
            ink,
            muted,
            line,
            button,
            accent,
            primary,
            primary_ink,
            light_square,
            dark_square,
            glass,
            edge,
            frame: match self {
                Theme::Default => None,
                Theme::Anime => Some((4.0, hex(0xff7ac6ff))),
                Theme::Football => Some((5.0, hex(0xffffffff))),
                Theme::Bleach => Some((3.0, hex(0x70737dff))),
                Theme::Winter => Some((4.0, hex(0xdff2ffff))),
            },
        }
    }

    pub fn apply(self, ctx: &egui::Context) {
        let p = self.palette();
        let mut v = egui::Visuals::dark();
        v.panel_fill = p.bg;
        v.window_fill = p.bg;
        v.extreme_bg_color = hex(0x00000066);
        v.faint_bg_color = hex(0xffffff0a);
        v.weak_text_color = Some(p.muted);
        v.hyperlink_color = p.accent;
        v.selection.bg_fill = p.primary;
        v.selection.stroke = Stroke::new(1.0, p.primary_ink);
        let radius = CornerRadius::same(match self {
            Theme::Bleach => 4,
            Theme::Anime => 12,
            _ => 9,
        });
        for w in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.corner_radius = radius;
            w.fg_stroke.color = p.ink;
            w.bg_stroke = Stroke::new(1.0, p.line);
            w.weak_bg_fill = p.button;
            w.bg_fill = p.button;
        }
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent);
        v.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
        ctx.set_theme(egui::Theme::Dark);
        ctx.set_visuals(v);
    }
}

/// Flat dark tokens for the game review screen.
pub mod review_tokens {
    use egui::Color32;
    pub const BG: Color32 = Color32::from_rgb(33, 32, 30);
    pub const CARD: Color32 = Color32::from_rgb(43, 42, 39);
    pub const BUTTON: Color32 = Color32::from_rgb(58, 56, 53);
    pub const ACTIVE: Color32 = Color32::from_rgb(76, 74, 70);
    pub const BORDER: Color32 = Color32::from_rgb(62, 60, 56);
    pub const TEXT: Color32 = Color32::from_rgb(228, 228, 226);
    pub const MUTED: Color32 = Color32::from_rgb(154, 152, 148);
    pub const GREEN: Color32 = Color32::from_rgb(105, 160, 62);
}
