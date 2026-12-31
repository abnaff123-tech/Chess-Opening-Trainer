//! Play bot sidebar: header, strength and colour, move list.

use egui::{Align2, CursorIcon, FontId, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::{
    free_play::card,
    panels::move_list,
    theme::{Palette, Theme},
    widgets,
};
use crate::app::{App, BotColor};

/// White, Black and Random as one bar, the chosen one filled.
fn colour_choice(ui: &mut Ui, choice: &mut BotColor, theme: Theme, p: &Palette) {
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
    let corner = widgets::radius(theme);
    ui.painter().rect_filled(bar, corner, p.panel);
    let options = [(BotColor::White, "White"), (BotColor::Black, "Black"), (BotColor::Random, "Random")];
    let width = bar.width() / options.len() as f32;
    for (i, (value, label)) in options.into_iter().enumerate() {
        let part = Rect::from_min_size(pos2(bar.left() + width * i as f32, bar.top()), vec2(width, bar.height()));
        let response = ui
            .interact(part, ui.scope_id().with(("colour", i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let chosen = *choice == value;
        if chosen {
            ui.painter().rect_filled(part.shrink(3.0), corner, p.primary);
        } else if response.hovered() {
            ui.painter().rect_filled(part.shrink(3.0), corner, p.accent.gamma_multiply(0.22));
        }
        let ink = if chosen { p.primary_ink } else { p.ink };
        ui.painter().text(part.center(), Align2::CENTER_CENTER, label, FontId::proportional(13.0), ink);
        if response.clicked() {
            *choice = value;
        }
    }
    ui.painter().rect_stroke(bar, corner, Stroke::new(1.0, p.edge), StrokeKind::Inside);
}

fn strength(app: &mut App, ui: &mut Ui, p: &Palette) {
    let mut elo = app.save.bot_elo.unwrap_or(1200);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Strength").color(p.ink));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(format!("{elo} Elo")).strong().color(p.accent));
        });
    });
    let visuals = ui.visuals_mut();
    visuals.selection.bg_fill = p.accent;
    visuals.widgets.inactive.bg_fill = p.button;
    ui.spacing_mut().slider_width = ui.available_width() - 12.0;
    let slider = egui::Slider::new(&mut elo, 400..=3200).step_by(50.0).show_value(false).trailing_fill(true);
    if ui.add(slider).changed() {
        app.save.bot_elo = Some(elo);
        app.dirty = true;
    }
}

pub fn panel(app: &mut App, ui: &mut Ui) {
    let theme = app.save.theme;
    let p = theme.palette();
    ui.spacing_mut().item_spacing.y = 10.0;

    if let Some(n) = app.notice.clone() {
        ui.colored_label(egui::Color32::LIGHT_RED, n);
        if ui.small_button("Dismiss").clicked() {
            app.notice = None;
        }
    }
    card(ui, theme, &p, |ui| {
        ui.label(widgets::title(theme, &p, "Play bot", 26.0));
        let status = if !app.bot.active {
            "Press New game to start."
        } else if app.bot.waiting.is_some() {
            "The bot is thinking..."
        } else {
            "Game in progress"
        };
        ui.label(RichText::new(status).color(p.muted));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if widgets::button(ui, "New game", theme, &p, true) {
                app.start_bot_game();
            }
            let can_undo = app.bot.active && app.game.cursor > 0;
            ui.add_enabled_ui(can_undo, |ui| {
                if widgets::button(ui, "Undo", theme, &p, false) {
                    app.undo_bot();
                }
            });
        });
        if let Some(e) = app.bot.error.clone() {
            ui.colored_label(egui::Color32::LIGHT_RED, e);
            if widgets::button(ui, "Try again", theme, &p, false) {
                app.bot.error = None;
            }
        }
    });
    card(ui, theme, &p, |ui| {
        strength(app, ui, &p);
        ui.add_space(6.0);
        ui.label(RichText::new("You play").color(p.ink));
        colour_choice(ui, &mut app.bot.color_choice, theme, &p);
    });
    // The move list takes the rest of the column.
    let height = (ui.available_height() - 72.0).max(110.0);
    card(ui, theme, &p, |ui| {
        ui.label(widgets::title(theme, &p, "Moves", 16.0));
        egui::ScrollArea::vertical()
            .id_salt("moves")
            .max_height(height)
            .min_scrolled_height(height)
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                if app.game.plies.is_empty() {
                    ui.label(RichText::new("No moves yet.").color(p.muted));
                } else {
                    move_list(app, ui);
                }
            });
    });
}
