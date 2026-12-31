//! The board screens: header bar and board beside a sidebar.

use egui::{Align, Layout, Rect, Shadow, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2};
use shakmaty::{Color, Position};

use super::{menu, openings, theme::hex, widgets};
use crate::app::App;

const HEADER: f32 = 56.0;
const GAP: f32 = 16.0;
/// Space between the board and its card.
const PAD: f32 = 14.0;

fn header(app: &mut App, ui: &mut Ui, rect: Rect) {
    let theme = app.save.theme;
    let p = theme.palette();
    menu::frame(ui.painter(), rect, theme, &p, false);
    let inner = rect.shrink2(vec2(18.0, 8.0));
    let layout = Layout::left_to_right(Align::Center);
    ui.scope_builder(UiBuilder::new().max_rect(inner).layout(layout), |ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        if widgets::button(ui, "Menu", theme, &p, false) {
            app.set_mode(crate::app::Mode::Menu);
        }
        let number = format!("Move {}", app.game.pos().fullmoves());
        ui.label(widgets::title(theme, &p, &number, 18.0));
        // A narrow bar has room for the colour only.
        let suffix = if rect.width() < 440.0 { "" } else { " to move" };
        if app.game.pos().turn() == Color::White {
            widgets::pill(ui, &format!("White{suffix}"), hex(0xecececff), hex(0x161616ff), p.muted);
        } else {
            widgets::pill(ui, &format!("Black{suffix}"), hex(0x000000ff), hex(0xf0f0f0ff), p.muted);
        }
        if let Some(result) = app.game.result_text() {
            ui.label(egui::RichText::new(result).strong().color(p.ink));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::button(ui, "Flip board", theme, &p, false) {
                app.board.flipped = !app.board.flipped;
            }
        });
    });
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let scroll = openings::scroll_id(app);
    layout(app, ui, scroll, openings::panel);
}

/// Header bar and framed board beside a sidebar; also used by Free play.
pub fn layout(app: &mut App, ui: &mut Ui, scroll: (u8, usize), panel: fn(&mut App, &mut Ui)) {
    let theme = app.save.theme;
    let p = theme.palette();
    let area = ui.available_rect_before_wrap().shrink(8.0);
    let sidebar = (area.width() * 0.3).clamp(360.0, 400.0);
    // The board card is square; the header sits above it.
    let card = (area.height() - HEADER - GAP).min(area.width() - sidebar - GAP).max(240.0).floor();
    let size = vec2(card + GAP + sidebar, HEADER + GAP + card);
    let min = pos2(area.center().x - size.x / 2.0, area.center().y - size.y / 2.0).max(area.min);

    header(app, ui, Rect::from_min_size(min, vec2(card, HEADER)));

    let board_card = Rect::from_min_size(min + vec2(0.0, HEADER + GAP), Vec2::splat(card));
    let shadow = Shadow { offset: [0, 8], blur: 28, spread: 0, color: hex(0x00000099) };
    ui.painter().add(shadow.as_shape(board_card, 16.0));
    menu::frame(ui.painter(), board_card, theme, &p, false);
    let board = board_card.shrink(PAD + p.frame.map_or(0.0, |f| f.0));
    ui.scope_builder(UiBuilder::new().max_rect(board), |ui| super::play_board(app, ui));

    let side = Rect::from_min_size(min + vec2(card + GAP, 0.0), vec2(sidebar, size.y));
    ui.painter().add(shadow.as_shape(side, 16.0));
    let edge = Stroke::new(1.0, p.edge);
    let corner = if theme == super::theme::Theme::Bleach { 2.0 } else { 16.0 };
    ui.painter().rect(side, corner, p.panel, edge, StrokeKind::Inside);
    ui.scope_builder(UiBuilder::new().max_rect(side.shrink(14.0)), |ui| {
        ui.set_clip_rect(side.shrink(2.0));
        egui::ScrollArea::vertical()
            .id_salt(scroll)
            .auto_shrink([false, false])
            .show(ui, |ui| panel(app, ui));
    });
}
