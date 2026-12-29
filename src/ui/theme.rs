use egui::Color32;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum Theme {
    Default,
    Anime,
    Football,
    #[default]
    Bleach,
    Winter,
}

pub struct Palette {
    pub dark: bool,
    pub light_square: Color32,
    pub dark_square: Color32,
    pub background: Color32,
    pub accent: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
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

    pub fn palette(self) -> Palette {
        let (dark, light_square, dark_square, background, accent) = match self {
            Theme::Default => (true, rgb(240, 217, 181), rgb(181, 136, 99), rgb(38, 36, 34), rgb(129, 182, 76)),
            Theme::Anime => (false, rgb(255, 240, 246), rgb(219, 142, 178), rgb(250, 232, 240), rgb(196, 64, 128)),
            Theme::Football => (true, rgb(180, 214, 154), rgb(79, 133, 71), rgb(20, 40, 26), rgb(240, 200, 60)),
            Theme::Bleach => (true, rgb(222, 214, 204), rgb(122, 104, 96), rgb(22, 20, 22), rgb(232, 118, 40)),
            Theme::Winter => (false, rgb(234, 242, 248), rgb(126, 163, 190), rgb(224, 234, 242), rgb(40, 104, 160)),
        };
        Palette { dark, light_square, dark_square, background, accent }
    }

    pub fn apply(self, ctx: &egui::Context) {
        let p = self.palette();
        let mut visuals = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        visuals.panel_fill = p.background;
        visuals.window_fill = p.background;
        visuals.selection.bg_fill = p.accent.gamma_multiply(0.45);
        visuals.hyperlink_color = p.accent;
        ctx.set_theme(if p.dark { egui::Theme::Dark } else { egui::Theme::Light });
        ctx.set_visuals(visuals);
    }
}
