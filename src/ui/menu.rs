//! The main menu and the theme list.

use egui::{
    epaint::RectShape,
    Align2, Color32, FontId, Painter, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

use super::theme::{Palette, Theme, hex};
use crate::app::{App, Mode};

/// (icon, title, subtitle, mode)
const MENU: [(&str, &str, &str, Option<Mode>); 7] = [
    ("free", "Free play", "Move both sides and analyse with Stockfish", Some(Mode::FreePlay)),
    ("bot", "Play bot", "Challenge Stockfish at the Elo you choose", Some(Mode::Bot)),
    ("review", "Review", "Analyse your games move by move", Some(Mode::Review)),
    ("open", "Openings", "Learn, drill and review your opening lines", Some(Mode::Openings)),
    ("pass", "Pass and play", "Two players, one board", Some(Mode::PassAndPlay)),
    ("theme", "Theme", "Customize your app appearance", None),
    ("quit", "Quit", "Close the application", None),
];

pub fn len(app: &App) -> usize {
    if app.theme_menu { Theme::ALL.len() + 1 } else { MENU.len() }
}

pub fn choose(app: &mut App, ctx: &egui::Context, index: usize) {
    if app.theme_menu {
        match Theme::ALL.get(index) {
            Some(&theme) => {
                app.save.theme = theme;
                theme.apply(ctx);
                app.dirty = true;
            }
            None => close_themes(app),
        }
        return;
    }
    match MENU[index] {
        (_, _, _, Some(mode)) => app.set_mode(mode),
        ("theme", ..) => {
            app.theme_menu = true;
            app.menu_index = 0;
        }
        _ => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
    }
}

fn close_themes(app: &mut App) {
    app.theme_menu = false;
    app.menu_index = 5;
}

struct Card<'a> {
    icon: Option<egui::Image<'static>>,
    title: &'a str,
    subtitle: &'a str,
    selected: bool,
    /// The arrow keys are in use, so hovering does not light a second card.
    keyboard: bool,
}

/// The card shape of each theme, shared with the opening cards.
pub(super) fn shapes(rect: Rect, theme: Theme, p: &Palette, hot: bool) -> Vec<Shape> {
    let mut out = Vec::new();
    let bleach = theme == Theme::Bleach;
    let border = if hot { p.accent } else { p.edge };
    if bleach {
        // Two cut corners and red brackets.
        let k = 10.0;
        let shape = vec![
            rect.left_top() + vec2(k, 0.0),
            rect.right_top(),
            rect.right_bottom() - vec2(0.0, k),
            rect.right_bottom() - vec2(k, 0.0),
            rect.left_bottom(),
            rect.left_top() + vec2(0.0, k),
        ];
        let fill = if hot { hex(0x3a0e14f2) } else { p.glass };
        out.push(Shape::convex_polygon(shape, fill, Stroke::new(2.0, border)));
        let inner = rect.shrink(6.0);
        let red = Stroke::new(2.0, hex(0xe0303cff));
        for (corner, dx, dy) in [
            (inner.left_top(), 18.0, 18.0_f32),
            (inner.right_top(), -18.0, 18.0),
            (inner.left_bottom(), 18.0, -18.0),
            (inner.right_bottom(), -18.0, -18.0),
        ] {
            out.push(Shape::line_segment([corner, corner + vec2(dx, 0.0)], red));
            out.push(Shape::line_segment([corner, corner + vec2(0.0, dy.clamp(-12.0, 12.0))], red));
        }
    } else {
        let stroke = Stroke::new(if hot { 2.0 } else { 1.0 }, border);
        out.push(Shape::Rect(RectShape::new(rect, 16.0, p.glass, stroke, StrokeKind::Inside)));
    }
    out
}

pub(super) fn frame(painter: &Painter, rect: Rect, theme: Theme, p: &Palette, hot: bool) {
    painter.extend(shapes(rect, theme, p, hot));
}

fn card(ui: &mut Ui, theme: Theme, p: &Palette, c: Card<'_>, compact: bool) -> bool {
    let bleach = theme == Theme::Bleach;
    let height = if compact { 54.0 } else { 68.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let hot = c.selected || (!c.keyboard && response.hovered());
    let painter = ui.painter().clone();
    frame(&painter, rect, theme, p, hot);

    let icon_side = if compact { 38.0 } else if bleach { 52.0 } else { 46.0 };
    let icon_box = Rect::from_center_size(pos2(rect.left() + 18.0 + icon_side / 2.0, rect.center().y), Vec2::splat(icon_side));
    let mut text_left = rect.left() + 20.0;
    if let Some(icon) = c.icon {
        if !bleach {
            painter.rect_filled(icon_box, 12.0, hex(0xffffff12));
        }
        let art = if bleach { icon_box } else { icon_box.shrink(icon_side * 0.19) };
        icon.paint_at(ui, art);
        text_left = icon_box.right() + 16.0;
    }
    let (title, size) = if bleach { (c.title.to_uppercase(), 21.0) } else { (c.title.to_string(), 17.0) };
    let centre = rect.center().y;
    painter.text(pos2(text_left, centre - 1.0), Align2::LEFT_BOTTOM, title, FontId::proportional(size), p.ink);
    painter.text(pos2(text_left, centre + 3.0), Align2::LEFT_TOP, c.subtitle, FontId::proportional(13.0), p.muted);
    if !bleach {
        let tip = pos2(rect.right() - 20.0, centre);
        let chevron = Stroke::new(2.0, p.accent);
        painter.line_segment([tip + vec2(-5.0, -5.0), tip], chevron);
        painter.line_segment([tip + vec2(-5.0, 5.0), tip], chevron);
    }
    response.clicked()
}

fn title(ui: &mut Ui, theme: Theme, p: &Palette, compact: bool) {
    let bleach = theme == Theme::Bleach;
    ui.vertical_centered(|ui| {
        if !bleach {
            let side = if compact { 40.0 } else { 62.0 };
            let art = match theme {
                Theme::Default => crate::asset!("themes/default/title.svg"),
                Theme::Anime => crate::asset!("themes/anime/title.svg"),
                Theme::Football => crate::asset!("themes/football/title.svg"),
                _ => crate::asset!("themes/winter/title.svg"),
            };
            ui.add(art.fit_to_exact_size(Vec2::splat(side)));
        }
        let text = "Chess Opening Trainer";
        if bleach {
            let font = FontId::new(34.0, theme.title_font());
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
            // A red drop shadow under white lettering.
            let at = rect.center();
            let upper = text.to_uppercase();
            ui.painter().text(at + vec2(0.0, 2.5), Align2::CENTER_CENTER, &upper, font.clone(), hex(0xa3121dff));
            ui.painter().text(at, Align2::CENTER_CENTER, &upper, font, hex(0xf0f0f4ff));
        } else {
            ui.label(RichText::new(text).size(32.0).strong().color(p.ink));
        }
        let size = if bleach { 17.0 } else { 12.0 };
        let color: Color32 = if bleach { hex(0xd6d6daff) } else { p.accent };
        ui.label(RichText::new(theme.subtitle().to_uppercase()).size(size).strong().color(color));
        ui.add_space(if compact { 2.0 } else { 10.0 });
    });
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let theme = app.save.theme;
    let palette = theme.palette();
    let area = ui.available_rect_before_wrap();
    let width = if theme == Theme::Bleach { 560.0 } else { 500.0_f32 }.min(area.width() - 24.0);
    // Wide windows put the menu on the right, clear of the wallpaper art.
    let left = if area.width() > 800.0 {
        area.right() - width - area.width() * 0.04
    } else {
        area.center().x - width / 2.0
    };
    let compact = area.height() < 820.0;
    // Using the mouse drops the keyboard highlight.
    if ctx.input(|i| i.pointer.delta() != Vec2::ZERO || i.pointer.any_pressed()) {
        app.menu_keyboard = false;
    }
    let keyboard = app.menu_keyboard;
    let column = Rect::from_min_max(pos2(left, area.top()), pos2(left + width, area.bottom()));
    let mut picked = None;
    ui.scope_builder(egui::UiBuilder::new().max_rect(column), |ui| {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let count = len(app) as f32;
            let content = count * if compact { 62.0 } else { 80.0 } + if compact { 120.0 } else { 190.0 };
            ui.add_space(((ui.available_height() - content) / 2.0).max(8.0));
            title(ui, theme, &palette, compact);
            ui.spacing_mut().item_spacing.y = if compact { 7.0 } else { 11.0 };
            if app.theme_menu {
                for (i, t) in Theme::ALL.into_iter().enumerate() {
                    let item = Card {
                        icon: Some(t.icon("badge")),
                        title: t.name(),
                        subtitle: t.description(),
                        selected: (keyboard && app.menu_index == i) || t == theme,
                        keyboard,
                    };
                    if card(ui, theme, &palette, item, compact) {
                        picked = Some(i);
                    }
                }
                let back = Card {
                    icon: None,
                    title: "Back",
                    subtitle: "Return to the main menu",
                    selected: keyboard && app.menu_index == Theme::ALL.len(),
                    keyboard,
                };
                if card(ui, theme, &palette, back, compact) {
                    picked = Some(Theme::ALL.len());
                }
            } else {
                for (i, (icon, title, subtitle, _)) in MENU.into_iter().enumerate() {
                    let item = Card {
                        icon: Some(theme.icon(icon)),
                        title,
                        subtitle,
                        selected: keyboard && app.menu_index == i,
                        keyboard,
                    };
                    if card(ui, theme, &palette, item, compact) {
                        picked = Some(i);
                    }
                }
            }
        });
    });
    if let Some(i) = picked {
        app.menu_index = i;
        choose(app, &ctx, i);
    }
}
