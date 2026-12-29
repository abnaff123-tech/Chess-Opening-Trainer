//! Review screen: status, moves, graph, playback, review box and engine box.

use egui::{Color32, RichText, Sense, Stroke, Ui, pos2, vec2};

use super::panels::{engine_box, move_list, playback};
use crate::{
    app::{App, SideFilter},
    review::{Review, math::Label},
};

fn color(label: Label) -> Color32 {
    match label {
        Label::Book => Color32::from_rgb(168, 136, 101),
        Label::Great => Color32::from_rgb(92, 139, 176),
        Label::Brilliant => Color32::from_rgb(27, 172, 166),
        Label::Miss => Color32::from_rgb(230, 108, 90),
        Label::Best | Label::Excellent => Color32::from_rgb(129, 182, 76),
        Label::Good => Color32::from_rgb(119, 170, 130),
        Label::Inaccuracy => Color32::from_rgb(214, 170, 40),
        Label::Mistake => Color32::from_rgb(230, 135, 40),
        Label::Blunder => Color32::from_rgb(220, 60, 50),
    }
}

/// White's winning chances over the game. Returns the clicked ply.
fn graph(ui: &mut Ui, review: &Review, cursor: usize) -> Option<usize> {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 90.0), Sense::click());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 3.0, Color32::from_gray(45));
    let n = review.white_win.len().saturating_sub(1).max(1);
    let x = |i: usize| rect.left() + rect.width() * i as f32 / n as f32;
    let points: Vec<_> = review
        .white_win
        .iter()
        .enumerate()
        .map(|(i, &w)| pos2(x(i), rect.bottom() - rect.height() * w as f32 / 100.0))
        .collect();
    for pair in points.windows(2) {
        painter.add(egui::Shape::convex_polygon(
            vec![pair[0], pair[1], pos2(pair[1].x, rect.bottom()), pos2(pair[0].x, rect.bottom())],
            Color32::from_gray(205),
            Stroke::NONE,
        ));
    }
    painter.hline(rect.x_range(), rect.center().y, Stroke::new(1.0, Color32::GRAY));
    for (i, m) in review.moves.iter().enumerate() {
        if matches!(m.label, Label::Brilliant | Label::Great | Label::Miss | Label::Mistake | Label::Blunder) {
            painter.circle_filled(points[i + 1], 3.5, color(m.label));
        }
    }
    painter.vline(x(cursor.min(n)), rect.y_range(), Stroke::new(2.0, Color32::from_rgb(232, 118, 40)));
    let click = response.interact_pointer_pos().filter(|_| response.clicked())?;
    Some(((click.x - rect.left()) / rect.width() * n as f32).round().clamp(0.0, n as f32) as usize)
}

fn results(app: &mut App, ui: &mut Ui) {
    let Some(review) = &app.review.result else {
        move_list(app, ui);
        playback(app, ui);
        return;
    };
    let pct = |a: Option<f64>| a.map_or("-".into(), |a| format!("{a:.1}%"));
    let i = &review.input;
    ui.label(format!("{} ({}): {}", i.white, i.white_elo, pct(review.white_accuracy)));
    ui.label(format!("{} ({}): {}", i.black, i.black_elo, pct(review.black_accuracy)));

    let cursor = app.game.cursor;
    if let Some(m) = cursor.checked_sub(1).and_then(|c| review.moves.get(c)) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&m.san).strong());
            ui.label(RichText::new(m.label.name()).color(color(m.label)).strong());
            if let Some(best) = m.best.as_ref().filter(|b| **b != m.san) {
                ui.label(format!("Best was {best}"));
            }
        });
        if let Some(o) = &m.opening {
            ui.weak(o);
        }
    }

    let mut jump = graph(ui, review, cursor);
    ui.horizontal(|ui| {
        ui.label("Show");
        ui.selectable_value(&mut app.review.filter, SideFilter::Both, "Both");
        ui.selectable_value(&mut app.review.filter, SideFilter::White, "White");
        ui.selectable_value(&mut app.review.filter, SideFilter::Black, "Black");
    });
    let shown: Vec<_> = review
        .moves
        .iter()
        .enumerate()
        .filter(|(_, m)| match app.review.filter {
            SideFilter::Both => true,
            SideFilter::White => m.white_moved,
            SideFilter::Black => !m.white_moved,
        })
        .collect();
    egui::ScrollArea::vertical().id_salt("moves").max_height(200.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        for (idx, m) in &shown {
            let number = i.game.pos_at(*idx);
            let dots = if m.white_moved { "." } else { "..." };
            let text = format!("{}{dots} {}  {}", shakmaty::Position::fullmoves(number), m.san, m.label.name());
            if ui.selectable_label(cursor == idx + 1, RichText::new(text).color(color(m.label))).clicked() {
                jump = Some(idx + 1);
            }
        }
    });
    ui.collapsing("Move label counts", |ui| {
        use Label::*;
        for l in [Brilliant, Great, Book, Best, Excellent, Good, Inaccuracy, Mistake, Miss, Blunder] {
            let n = shown.iter().filter(|(_, m)| m.label == l).count();
            ui.colored_label(color(l), format!("{}: {n}", l.name()));
        }
    });
    let mut save = false;
    ui.horizontal(|ui| {
        save = ui.button("Save review (CSV)").clicked();
        if ui.button("Copy review").clicked() {
            ui.ctx().copy_text(review.to_tsv());
        }
    });
    if let Some(j) = jump {
        app.game.cursor = j;
    }
    playback(app, ui);
    if save {
        app.save_csv();
    }
}

pub fn panel(app: &mut App, ui: &mut Ui) {
    ui.heading("Game review");
    if !app.review.status.is_empty() {
        ui.weak(&app.review.status);
    }
    if let Some((_, done, total)) = app.review.running {
        ui.add(egui::ProgressBar::new(done as f32 / total.max(1) as f32).text(format!("{done} / {total}")));
        if ui.button("Cancel").clicked() {
            app.cancel_review();
        }
    }
    results(app, ui);

    ui.separator();
    ui.horizontal(|ui| {
        let field = ui.add(
            egui::TextEdit::singleline(&mut app.save.cc_user).hint_text("Chess.com username").desired_width(170.0),
        );
        if field.lost_focus() {
            app.dirty = true;
        }
        let ready = app.review.games_wait.is_none() && !app.save.cc_user.trim().is_empty();
        if ui.add_enabled(ready, egui::Button::new("Fetch games")).clicked() {
            app.fetch_games();
        }
    });
    ui.horizontal(|ui| {
        let idle = app.review.running.is_none();
        if ui.add_enabled(idle, egui::Button::new("Review game")).clicked() {
            app.start_review();
        }
        if ui.button("Load PGN").clicked() {
            app.load_pgn_dialog();
        }
    });
    let mut open = None;
    if !app.review.games.is_empty() {
        egui::ScrollArea::vertical().id_salt("games").max_height(180.0).show(ui, |ui| {
            for (i, g) in app.review.games.iter().enumerate() {
                let rating = |r: Option<u32>| r.map_or("?".into(), |r| r.to_string());
                let text = format!(
                    "{} ({}) - {} ({})  {}",
                    g.white,
                    rating(g.white_elo),
                    g.black,
                    rating(g.black_elo),
                    g.time_class
                );
                if ui.button(text).clicked() {
                    open = Some(i);
                }
            }
        });
    }
    if let Some(i) = open {
        app.open_fetched(i);
    }
    engine_box(app, ui);
}
