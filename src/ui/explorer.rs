//! The opening explorer as a table: move, games and a win/draw/loss bar.

use egui::{Align2, Color32, CursorIcon, FontId, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::theme::{Palette, Theme, hex};
use crate::{app::App, app::DbSource, net::lichess::MoveStat};

const ROW: f32 = 34.0;
const MOVE: f32 = 56.0;
const GAMES: f32 = 62.0;

/// Three significant figures: 950, 1.25k, 20.8k, 303k, 1.37M.
pub fn compact(n: u64) -> String {
    if n < 1000 {
        return n.to_string();
    }
    let (value, suffix) = if n < 999_500 { (n as f64 / 1e3, "k") } else { (n as f64 / 1e6, "M") };
    let decimals = if value < 9.995 { 2 } else if value < 99.95 { 1 } else { 0 };
    format!("{value:.decimals$}{suffix}")
}

/// The stacked bar, with a percentage in each segment wide enough to hold it.
fn bar(ui: &Ui, rect: Rect, m: &MoveStat, p: &Palette) {
    let total = m.total().max(1) as f32;
    let parts = [
        (m.white, hex(0xececefff), hex(0x151515ff)),
        (m.draws, hex(0x80848cff), hex(0xffffffff)),
        (m.black, hex(0x17171aff), hex(0xf0f0f0ff)),
    ];
    let mut left = rect.left();
    for (count, fill, ink) in parts {
        let share = count as f32 / total;
        let part = Rect::from_min_size(pos2(left, rect.top()), vec2(rect.width() * share, rect.height()));
        ui.painter().rect_filled(part, 0.0, fill);
        if part.width() >= 28.0 {
            let text = format!("{:.0}%", 100.0 * share);
            ui.painter().text(part.center(), Align2::CENTER_CENTER, text, FontId::proportional(10.0), ink);
        }
        left = part.right();
    }
    // Keeps the black segment visible on dark cards.
    ui.painter().rect_stroke(rect, 2.0, Stroke::new(1.0, p.muted.gamma_multiply(0.6)), StrokeKind::Outside);
}

fn empty(ui: &mut Ui, p: &Palette, text: &str) {
    ui.add_space(28.0);
    ui.vertical_centered(|ui| ui.label(RichText::new(text).color(p.muted)));
    ui.add_space(28.0);
}

/// Draws the table and returns the SAN of a clicked move.
pub fn table(app: &App, ui: &mut Ui, theme: Theme, p: &Palette) -> Option<String> {
    if app.db.source == DbSource::Off {
        empty(ui, p, "Database is off — select a database above to view candidate moves and stats.");
        return None;
    }
    let Some(data) = &app.db.data else {
        let waiting = if app.db.status.is_empty() { "Loading..." } else { &app.db.status };
        empty(ui, p, waiting);
        return None;
    };
    if data.moves.is_empty() {
        empty(ui, p, "No games from this position.");
        return None;
    }
    ui.spacing_mut().item_spacing.y = 0.0;
    let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    let font = FontId::new(11.0, theme.title_font());
    for (x, text) in [(8.0, "MOVE"), (8.0 + MOVE, "GAMES"), (8.0 + MOVE + GAMES, "W / D / B")] {
        let at = pos2(head.left() + x, head.center().y);
        ui.painter().text(at, Align2::LEFT_CENTER, text, font.clone(), p.muted);
    }
    ui.painter().hline(head.x_range(), head.bottom(), Stroke::new(1.0, p.edge));

    let mut chosen = None;
    for (i, m) in data.moves.iter().take(12).enumerate() {
        let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
        let response = response.on_hover_cursor(CursorIcon::PointingHand);
        if response.hovered() {
            ui.painter().rect_filled(row, 4.0, p.accent.gamma_multiply(0.22));
        } else if i % 2 == 1 {
            ui.painter().rect_filled(row, 4.0, Color32::from_white_alpha(8));
        }
        let y = row.center().y;
        let ink = if response.hovered() { p.accent } else { p.ink };
        let at = pos2(row.left() + 8.0, y);
        ui.painter().text(at, Align2::LEFT_CENTER, &m.san, FontId::proportional(15.0), ink);
        let at = pos2(row.left() + 8.0 + MOVE, y);
        ui.painter().text(at, Align2::LEFT_CENTER, compact(m.total()), FontId::proportional(13.0), p.muted);
        let stats = Rect::from_min_max(pos2(row.left() + 8.0 + MOVE + GAMES, y - 8.0), pos2(row.right() - 8.0, y + 8.0));
        bar(ui, stats, m, p);
        let pct = |n: u64| 100.0 * n as f64 / m.total().max(1) as f64;
        let tip = format!(
            "{} games\nWhite {:.1}%  ·  Draw {:.1}%  ·  Black {:.1}%",
            m.total(), pct(m.white), pct(m.draws), pct(m.black)
        );
        if response.on_hover_text(tip).clicked() {
            chosen = Some(m.san.clone());
        }
    }
    chosen
}

#[cfg(test)]
mod tests {
    use super::compact;

    #[test]
    fn counts_are_compact() {
        for (n, text) in [
            (0, "0"), (999, "999"), (1_250, "1.25k"), (20_812, "20.8k"), (303_400, "303k"),
            (999_700, "1.00M"), (1_070_000, "1.07M"), (1_368_125, "1.37M"),
        ] {
            assert_eq!(compact(n), text);
        }
    }
}
