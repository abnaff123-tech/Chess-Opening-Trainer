//! The opening cards: search, colour filter and one card per opening.

use egui::{
    Align2, Color32, CursorIcon, FontId, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
    pos2, text::LayoutJob, vec2,
};
use shakmaty::{Chess, Color, Position, Square};

use super::{
    board::piece_image,
    icons::{self, Icon},
    menu,
    theme::{Palette, Theme, hex},
};
use crate::{app::App, training::Opening};

const CARD_HEIGHT: f32 = 172.0;
const GAP: f32 = 18.0;
/// Narrowest window area that still fits two cards side by side.
const TWO_COLUMNS: f32 = 900.0;

/// A small, still board.
fn thumbnail(ui: &mut Ui, rect: Rect, pos: &Chess, flipped: bool, p: &Palette) {
    let size = rect.width() / 8.0;
    for square in Square::ALL {
        let (f, r) = (square.file().to_u32() as f32, square.rank().to_u32() as f32);
        let (col, row) = if flipped { (7.0 - f, r) } else { (f, 7.0 - r) };
        let cell = Rect::from_min_size(rect.min + vec2(col, row) * size, Vec2::splat(size));
        let fill = if square.is_light() { p.light_square } else { p.dark_square };
        ui.painter().rect_filled(cell, 0.0, fill);
        if let Some(piece) = pos.board().piece_at(square) {
            piece_image(piece).paint_at(ui, cell);
        }
    }
}

/// Text cut off with an ellipsis after `rows` lines.
fn clipped(ui: &Ui, text: &str, size: f32, color: Color32, width: f32, rows: usize) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::simple(text.to_string(), FontId::proportional(size), color, width);
    job.wrap.max_rows = rows;
    ui.painter().layout_job(job)
}

fn card(ui: &mut Ui, theme: Theme, rect: Rect, o: &Opening, mastered: usize, due: usize, p: &Palette) -> bool {
    let response = ui
        .interact(rect, ui.scope_id().with(("opening", &o.name)), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let hot = response.hovered();
    menu::frame(ui.painter(), rect, theme, p, hot);

    let side = CARD_HEIGHT - 24.0;
    let board = Rect::from_min_size(rect.min + Vec2::splat(12.0), Vec2::splat(side));
    let mut pos = Chess::default();
    for &m in o.shared_start(6) {
        pos.play_unchecked(m);
    }
    thumbnail(ui, board, &pos, o.color == Color::Black, p);

    let left = board.right() + 14.0;
    let right = rect.right() - 18.0;
    let width = right - left;
    let painter = ui.painter().clone();
    let name = clipped(ui, &o.name, 18.0, p.ink, width, 1);
    painter.galley(pos2(left, rect.top() + 10.0), name, p.ink);

    // Which colour you play.
    let white = o.color == Color::White;
    let (tag, fill, ink) = if white {
        ("WHITE", hex(0xecececff), hex(0x161616ff))
    } else {
        ("BLACK", hex(0x000000ff), hex(0xf0f0f0ff))
    };
    let badge = Rect::from_min_size(pos2(left, rect.top() + 38.0), vec2(48.0, 16.0));
    painter.rect(badge, 3.0, fill, Stroke::new(1.0, p.muted), StrokeKind::Inside);
    painter.text(badge.center(), Align2::CENTER_CENTER, tag, FontId::proportional(10.0), ink);

    let about = clipped(ui, &o.about, 13.0, p.muted, width, 3);
    painter.galley(pos2(left, rect.top() + 60.0), about, p.muted);

    let count = format!("{} lines", o.lines.len());
    let at = pos2(left, rect.bottom() - 47.0);
    let drawn = painter.text(at, Align2::LEFT_BOTTOM, count, FontId::proportional(12.0), p.muted);
    let mut note = drawn.right_bottom() + vec2(8.0, 0.0);
    if mastered > 0 {
        let text = format!("{mastered} mastered");
        let drawn = painter.text(note, Align2::LEFT_BOTTOM, text, FontId::proportional(12.0), p.accent);
        note = drawn.right_bottom() + vec2(8.0, 0.0);
    }
    if due > 0 {
        let text = format!("{due} due");
        painter.text(note, Align2::LEFT_BOTTOM, text, FontId::proportional(12.0), hex(0xffb347ff));
    }

    let bar = Rect::from_min_max(pos2(left, rect.bottom() - 40.0), pos2(right, rect.bottom() - 35.0));
    painter.rect_filled(bar, 3.0, hex(0xffffff24));
    if mastered > 0 {
        let share = mastered as f32 / o.lines.len() as f32;
        let filled = vec2((bar.width() * share).max(6.0), bar.height());
        painter.rect_filled(Rect::from_min_size(bar.min, filled), 3.0, p.accent);
    }

    let start = if hot { p.accent } else { p.ink };
    let at = pos2(left, rect.bottom() - 12.0);
    let drawn = painter.text(at, Align2::LEFT_BOTTOM, "Start learning", FontId::proportional(14.0), start);
    let arrow = pos2(drawn.right() + 14.0, drawn.center().y);
    icons::paint(&painter, arrow, Icon::ArrowRight, start, 0.75);
    response.clicked()
}

fn heading(ui: &mut Ui, theme: Theme, p: &Palette, lines: usize, count: usize) {
    ui.vertical_centered(|ui| {
        ui.add_space(14.0);
        let bleach = theme == Theme::Bleach;
        let title = if bleach { "CHESS OPENING COURSES" } else { "Chess Opening Courses" };
        let font = FontId::new(34.0, theme.title_font());
        ui.label(RichText::new(title).font(font).strong().color(p.ink));
        if !theme.subtitle().is_empty() {
            let edition = theme.subtitle().to_uppercase();
            ui.label(RichText::new(edition).size(13.0).strong().color(p.accent));
        }
        let text = format!("{count} openings and {lines} lines to learn and drill");
        ui.label(RichText::new(text).size(15.0).color(p.muted));
        ui.add_space(22.0);
    });
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let theme = app.save.theme;
    let p = theme.palette();
    let now = crate::now();
    let mut open = None;
    let mut start_due = false;
    let mut menu = false;
    let mut clear = false;

    ui.horizontal(|ui| menu = ui.button("Menu").clicked());
    if let Some(n) = &app.notice {
        ui.colored_label(Color32::LIGHT_RED, n);
    }
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let width = (ui.available_width() - 32.0).min(1100.0);
        let margin = (ui.available_width() - width) / 2.0;
        let column = Rect::from_min_size(ui.cursor().min + vec2(margin, 0.0), vec2(width, f32::INFINITY));
        ui.scope_builder(egui::UiBuilder::new().max_rect(column), |ui| {
            let all = &app.openings.all;
            heading(ui, theme, &p, all.iter().map(|o| o.lines.len()).sum(), all.len());

            let due: Vec<usize> = all
                .iter()
                .map(|o| (0..o.lines.len()).filter(|&l| app.save.openings.is_due(&o.line_key(l), now)).count())
                .collect();
            let total: usize = due.iter().sum();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().button_padding = vec2(12.0, 7.0);
                let search = egui::TextEdit::singleline(&mut app.openings.search)
                    .hint_text("Search openings...")
                    .desired_width(260.0)
                    .margin(vec2(10.0, 7.0));
                ui.add(search);
                for (label, value) in
                    [("All", None), ("White", Some(Color::White)), ("Black", Some(Color::Black))]
                {
                    if ui.selectable_label(app.openings.filter == value, label).clicked() {
                        app.openings.filter = value;
                    }
                }
                ui.add_space(12.0);
                let review = egui::Button::new(format!("Review due ({total})"));
                start_due = ui.add_enabled(total > 0, review).clicked();
            });
            ui.add_space(GAP);

            // Search matches the opening, or the name of one of its variations.
            let query = app.openings.search.trim().to_lowercase().replace('\'', "’");
            let hit = |s: &str| s.to_lowercase().contains(&query);
            let shown: Vec<usize> = (0..all.len())
                .filter(|&i| app.openings.filter.is_none_or(|c| all[i].color == c))
                .filter(|&i| hit(&all[i].name) || all[i].lines.iter().any(|l| hit(&l.group) || hit(&l.name)))
                .collect();
            if shown.is_empty() {
                ui.weak("No opening matches that search.");
            }
            let columns = if width >= TWO_COLUMNS { 2 } else { 1 };
            let card_width = (width - GAP * (columns - 1) as f32) / columns as f32;
            for row in shown.chunks(columns) {
                let (rect, _) = ui.allocate_exact_size(vec2(width, CARD_HEIGHT), Sense::hover());
                for (column, &i) in row.iter().enumerate() {
                    let at = rect.min + vec2(column as f32 * (card_width + GAP), 0.0);
                    let slot = Rect::from_min_size(at, vec2(card_width, CARD_HEIGHT));
                    let mastered = all[i].mastered(&app.save.openings, now);
                    if ui.is_rect_visible(slot) && card(ui, theme, slot, &all[i], mastered, due[i], &p) {
                        open = Some(i);
                    }
                }
                ui.add_space(GAP - ui.spacing().item_spacing.y);
            }
            ui.add_space(8.0);
            clear = ui.button("Clear saved progress").clicked();
            ui.add_space(12.0);
        });
    });

    if clear {
        app.save.openings = Default::default();
        app.dirty = true;
    }
    if menu {
        app.set_mode(crate::app::Mode::Menu);
    }
    if let Some(i) = open {
        app.course(i);
    }
    if start_due {
        app.start_due();
    }
}
