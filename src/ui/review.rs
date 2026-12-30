//! Review screen: status, moves, graph, playback, review box and engine box.

use egui::{
    Align2, Color32, FontId, Frame, Margin, Painter, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, Vec2,
    pos2, vec2,
};
use shakmaty::{Piece, Position};

use super::board::piece_image;
use super::panels::{engine_box, move_list, playback};
use crate::{
    app::App,
    chess::Game,
    review::{Review, math::Label},
};

fn color(label: Label) -> Color32 {
    let c = match label {
        Label::Brilliant => 0x1baca6,
        Label::Great => 0x5c8bb0,
        Label::Best | Label::Excellent => 0x81b64c,
        Label::Good => 0x95b776,
        Label::Book => 0xa88865,
        Label::Inaccuracy => 0xf7c631,
        Label::Mistake => 0xffa459,
        Label::Miss => 0xff7769,
        Label::Blunder => 0xfa412d,
    };
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// The round annotation icon, drawn so that no font glyphs are needed.
pub fn badge(p: &Painter, c: Pos2, r: f32, label: Label) {
    p.circle_filled(c, r, color(label));
    let at = |x: f32, y: f32| c + vec2(x, y) * r;
    let white = Color32::WHITE;
    let pen = Stroke::new(r * 0.24, white);
    let line = |a: Pos2, b: Pos2| p.line_segment([a, b], pen);
    let text = |t: &str| {
        p.text(c, Align2::CENTER_CENTER, t, FontId::proportional(r * 1.35), white);
    };
    match label {
        Label::Brilliant => text("!!"),
        Label::Great => text("!"),
        Label::Inaccuracy => text("?!"),
        Label::Mistake => text("?"),
        Label::Blunder => text("??"),
        Label::Good => {
            line(at(-0.5, 0.0), at(-0.12, 0.38));
            line(at(-0.12, 0.38), at(0.52, -0.34));
        }
        Label::Miss => {
            line(at(-0.4, -0.4), at(0.4, 0.4));
            line(at(-0.4, 0.4), at(0.4, -0.4));
        }
        Label::Best => {
            // A star is not convex, so it is a fan of triangles around the centre.
            let tip = |i: usize| {
                let a = i as f32 * std::f32::consts::PI / 5.0;
                let d = if i % 2 == 0 { 0.7 } else { 0.3 };
                at(d * a.sin(), -d * a.cos())
            };
            for i in 0..10 {
                p.add(Shape::convex_polygon(vec![c, tip(i), tip(i + 1)], white, Stroke::NONE));
            }
        }
        Label::Excellent => {
            // Thumbs up: cuff, fist and thumb.
            p.rect_filled(Rect::from_min_max(at(-0.58, -0.05), at(-0.3, 0.55)), 0.0, white);
            p.rect_filled(Rect::from_min_max(at(-0.2, -0.08), at(0.55, 0.55)), r * 0.15, white);
            line(at(-0.05, 0.0), at(0.14, -0.55));
        }
        Label::Book => {
            for side in [-1.0, 1.0] {
                let page = vec![at(0.07 * side, -0.3), at(0.62 * side, -0.45), at(0.62 * side, 0.35), at(0.07 * side, 0.5)];
                p.add(Shape::convex_polygon(page, white, Stroke::NONE));
            }
        }
    }
}

fn icon(ui: &mut Ui, label: Label, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    badge(ui.painter(), rect.center(), size / 2.0, label);
}

/// The piece that made move `i`.
fn piece_of(game: &Game, i: usize) -> Option<Piece> {
    game.plies[i].mv.role().of(game.pos_at(i).turn()).into()
}

fn piece_icon(ui: &mut Ui, game: &Game, i: usize, rect: Rect) {
    ui.painter().rect_filled(rect, 3.0, Color32::from_gray(150));
    if let Some(piece) = piece_of(game, i) {
        piece_image(piece).paint_at(ui, rect);
    }
}

/// White's winning chances over the game. Returns the clicked ply.
fn graph(ui: &mut Ui, review: &Review, cursor: usize) -> Option<usize> {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 90.0), Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, Color32::from_rgb(64, 61, 57));
    let n = review.white_win.len().saturating_sub(1).max(1);
    let x = |i: usize| rect.left() + rect.width() * i as f32 / n as f32;
    let points: Vec<_> = review
        .white_win
        .iter()
        .enumerate()
        .map(|(i, &w)| pos2(x(i), rect.bottom() - rect.height() * w as f32 / 100.0))
        .collect();
    for pair in points.windows(2) {
        let area = vec![pair[0], pair[1], pos2(pair[1].x, rect.bottom()), pos2(pair[0].x, rect.bottom())];
        painter.add(Shape::convex_polygon(area, Color32::WHITE, Stroke::NONE));
    }
    painter.hline(rect.x_range(), rect.center().y, Stroke::new(1.5, Color32::from_gray(140)));
    painter.vline(x(cursor.min(n)), rect.y_range(), Stroke::new(2.0, Color32::from_rgb(226, 150, 80)));
    for (i, m) in review.moves.iter().enumerate() {
        use Label::*;
        if cursor == i + 1 || matches!(m.label, Brilliant | Great | Inaccuracy | Mistake | Miss | Blunder) {
            painter.circle_filled(points[i + 1], 3.5, color(m.label));
        }
    }
    let at = response.interact_pointer_pos()?;
    Some(((at.x - rect.left()) / rect.width() * n as f32).round().clamp(0.0, n as f32) as usize)
}

/// Accuracy and label counts, White on the left and Black on the right.
fn summary(ui: &mut Ui, review: &Review) {
    let input = &review.input;
    let pct = |a: Option<f64>| a.map_or("-".into(), |a| format!("{a:.1}"));
    egui::Grid::new("summary").num_columns(4).min_col_width(50.0).spacing([14.0, 5.0]).show(ui, |ui| {
        ui.label("Players");
        ui.strong(&input.white);
        ui.label("");
        ui.strong(&input.black);
        ui.end_row();
        ui.label("Accuracy");
        ui.label(RichText::new(pct(review.white_accuracy)).size(18.0).strong());
        ui.label("");
        ui.label(RichText::new(pct(review.black_accuracy)).size(18.0).strong());
        ui.end_row();
        use Label::*;
        for l in [Brilliant, Great, Book, Best, Excellent, Good, Inaccuracy, Mistake, Miss, Blunder] {
            let count = |white| review.moves.iter().filter(|m| m.label == l && m.white_moved == white).count();
            ui.label(l.name());
            ui.colored_label(color(l), count(true).to_string());
            icon(ui, l, 18.0);
            ui.colored_label(color(l), count(false).to_string());
            ui.end_row();
        }
    });
}

/// The white speech box that explains the current move.
fn coach(ui: &mut Ui, review: &Review, i: usize) {
    let m = &review.moves[i];
    let verdict = match m.label {
        Label::Book if review.moves.get(i + 1).is_none_or(|n| n.label != Label::Book) => "is the last book move",
        Label::Book => "is a book move",
        Label::Brilliant => "is brilliant",
        Label::Great => "is a great move",
        Label::Best => "is the best move",
        Label::Excellent => "is excellent",
        Label::Good => "is good",
        Label::Inaccuracy => "is an inaccuracy",
        Label::Mistake => "is a mistake",
        Label::Miss => "is a miss",
        Label::Blunder => "is a blunder",
    };
    Frame::new().fill(Color32::WHITE).corner_radius(10.0).inner_margin(Margin::same(10)).show(ui, |ui| {
        *ui.visuals_mut() = egui::Visuals::light();
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            icon(ui, m.label, 24.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
            piece_icon(ui, &review.input.game, i, rect);
            ui.label(RichText::new(&m.san).strong().size(15.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(review.evaluation(i)).strong().background_color(Color32::from_gray(225)));
            });
        });
        ui.label(RichText::new(format!("{} {verdict}", m.san)).color(Color32::from_gray(40)).strong());
        if let Some(best) = m.best.as_ref().filter(|b| **b != m.san && m.label != Label::Book) {
            ui.label(format!("The best move was {best}."));
        }
        if let Some(o) = &m.opening {
            ui.weak(o);
        }
    });
}

/// One boxed move: piece, name and annotation.
fn move_box(ui: &mut Ui, review: &Review, i: usize, width: f32, current: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
    let fill = if current { 95 } else if response.hovered() { 72 } else { 58 };
    ui.painter().rect_filled(rect, 5.0, Color32::from_gray(fill));
    let mid = rect.left_center();
    piece_icon(ui, &review.input.game, i, Rect::from_center_size(mid + vec2(15.0, 0.0), Vec2::splat(22.0)));
    let m = &review.moves[i];
    ui.painter().text(mid + vec2(32.0, 0.0), Align2::LEFT_CENTER, &m.san, FontId::proportional(14.0), Color32::WHITE);
    badge(ui.painter(), rect.right_center() - vec2(13.0, 0.0), 9.0, m.label);
    response.on_hover_text(m.label.name())
}

fn move_table(ui: &mut Ui, review: &Review, cursor: usize, follow: bool) -> Option<usize> {
    let mut jump = None;
    let game = &review.input.game;
    egui::ScrollArea::vertical().id_salt("moves").max_height(200.0).show(ui, |ui| {
        let width = ((ui.available_width() - 34.0 - 2.0 * ui.spacing().item_spacing.x) / 2.0).floor();
        let mut i = 0;
        while i < review.moves.len() {
            ui.horizontal(|ui| {
                let number = game.pos_at(i).fullmoves();
                ui.add_sized([34.0, 28.0], egui::Label::new(format!("{number}.")));
                for white in [true, false] {
                    if review.moves.get(i).is_some_and(|m| m.white_moved == white) {
                        let response = move_box(ui, review, i, width, cursor == i + 1);
                        if follow && cursor == i + 1 {
                            response.scroll_to_me(None);
                        }
                        if response.clicked() {
                            jump = Some(i + 1);
                        }
                        i += 1;
                    } else {
                        ui.allocate_space(vec2(width, 28.0));
                    }
                }
            });
        }
    });
    jump
}

fn green_button(ui: &mut Ui, text: &str) -> bool {
    let button = egui::Button::new(RichText::new(text).size(17.0).strong().color(Color32::WHITE))
        .fill(Color32::from_rgb(105, 160, 62))
        .min_size(vec2(ui.available_width(), 38.0));
    ui.add(button).clicked()
}

/// Large playback buttons, including autoplay.
fn controls(app: &mut App, ui: &mut Ui) {
    let id = egui::Id::unique("review_autoplay");
    let now = ui.input(|i| i.time);
    let mut next: Option<f64> = ui.data(|d| d.get_temp(id)).flatten();
    let end = app.game.plies.len();
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 4.0 * ui.spacing().item_spacing.x) / 5.0;
        let mut button = |text: &str| ui.add_sized([width, 36.0], egui::Button::new(RichText::new(text).size(18.0))).clicked();
        if button("⏮") {
            (app.game.cursor, next) = (0, None);
        }
        if button("⏴") {
            app.game.back();
            next = None;
        }
        if button(if next.is_some() { "⏸" } else { "▶" }) {
            next = next.is_none().then_some(now);
        }
        if button("⏵") {
            app.game.forward();
            next = None;
        }
        if button("⏭") {
            (app.game.cursor, next) = (end, None);
        }
    });
    if next.is_some_and(|t| now >= t) {
        app.game.forward();
        next = (app.game.cursor < end).then_some(now + 1.0);
        ui.ctx().request_repaint();
    }
    if let Some(t) = next {
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64((t - now).max(0.0)));
    }
    ui.data_mut(|d| d.insert_temp(id, next));
}

fn results(app: &mut App, ui: &mut Ui) {
    if app.review.result.is_none() {
        move_list(app, ui);
        playback(app, ui);
        return;
    }
    let mut save = false;
    Frame::new().fill(Color32::from_rgb(38, 36, 33)).corner_radius(8.0).inner_margin(Margin::same(8)).show(ui, |ui| {
        *ui.visuals_mut() = egui::Visuals::dark();
        ui.visuals_mut().override_text_color = Some(Color32::from_gray(225));
        ui.set_width(ui.available_width());
        let Some(review) = &app.review.result else { return };
        let cursor = app.game.cursor.min(review.moves.len());
        let seen = egui::Id::unique("review_cursor");
        let follow = ui.data(|d| d.get_temp::<usize>(seen)) != Some(cursor);
        ui.data_mut(|d| d.insert_temp(seen, cursor));
        let mut jump = None;
        if cursor == 0 {
            summary(ui, review);
            if green_button(ui, "Start review") {
                jump = Some(1);
            }
        } else {
            coach(ui, review, cursor - 1);
            if green_button(ui, "➡ Next") {
                jump = Some((cursor + 1).min(review.moves.len()));
            }
        }
        jump = move_table(ui, review, cursor, follow).or(jump);
        jump = graph(ui, review, cursor).or(jump);
        if let Some(j) = jump {
            app.game.cursor = j;
        }
        controls(app, ui);
        ui.horizontal(|ui| {
            save = ui.button("Save review (CSV)").clicked();
            if ui.button("Copy review").clicked()
                && let Some(review) = &app.review.result
            {
                ui.ctx().copy_text(review.to_tsv());
            }
        });
    });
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
