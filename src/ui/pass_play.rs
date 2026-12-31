//! Pass and play sidebar: header, board option and move list.

use egui::{RichText, Ui};

use super::{
    free_play::{card, switch},
    panels::move_list,
    widgets,
};
use crate::app::App;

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
        ui.label(widgets::title(theme, &p, "Pass and play", 26.0));
        ui.label(RichText::new("Two players, one board").color(p.muted));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if widgets::button(ui, "New game", theme, &p, true) {
                app.new_game();
            }
            if widgets::button(ui, "Undo", theme, &p, false) {
                app.game.undo();
            }
        });
    });
    card(ui, theme, &p, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Flip the board for each player").color(p.ink));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                switch(ui, &mut app.auto_flip, &p);
            });
        });
    });
    // The move list takes the rest of the column.
    let height = (ui.available_height() - 72.0).max(140.0);
    card(ui, theme, &p, |ui| {
        ui.label(widgets::title(theme, &p, "Moves", 16.0));
        egui::ScrollArea::vertical()
            .id_salt("moves")
            .max_height(height - 30.0)
            .min_scrolled_height(height - 30.0)
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                if app.game.plies.is_empty() {
                    ui.label(RichText::new("No moves yet. White starts.").color(p.muted));
                } else {
                    move_list(app, ui);
                }
            });
    });
}
