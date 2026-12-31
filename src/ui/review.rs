//! Review sidebar, player strips and eval bar.

use egui::{
    Align2, Color32, FontId, Frame, Margin, Painter, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, Vec2,
    pos2, vec2,
};
use shakmaty::{Color, Piece, Position, Role};

use super::board::piece_image;
use super::panels::{engine_box, move_list};
use super::theme::review_tokens::*;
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

fn card() -> Frame {
    Frame::new().fill(CARD).stroke(Stroke::new(1.0, BORDER)).corner_radius(6.0).inner_margin(Margin::same(8))
}

fn mono(text: impl Into<String>) -> RichText {
    RichText::new(text).monospace()
}

fn primary(ui: &mut Ui, text: &str) -> bool {
    ui.add(egui::Button::new(RichText::new(text).strong().color(Color32::WHITE)).fill(GREEN)).clicked()
}

/// Flat dark widgets for everything on this screen.
fn style(ui: &mut Ui) {
    let v = ui.visuals_mut();
    *v = egui::Visuals::dark();
    v.override_text_color = Some(TEXT);
    v.weak_text_color = Some(MUTED);
    v.selection.bg_fill = GREEN;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    for (w, fill) in [(&mut v.widgets.inactive, BUTTON), (&mut v.widgets.hovered, ACTIVE), (&mut v.widgets.active, ACTIVE)] {
        w.weak_bg_fill = fill;
        w.bg_fill = fill;
        w.bg_stroke = Stroke::NONE;
    }
}

/// Name, rating and captured material above or below the board.
pub fn player_strip(app: &App, ui: &mut Ui, color: Color) {
    let (name, elo) = match color {
        Color::White => (&app.review.white, app.review.white_elo),
        Color::Black => (&app.review.black, app.review.black_elo),
    };
    ui.label(RichText::new(name).strong());
    if let Some(elo) = elo {
        ui.label(mono(format!("({elo})")).weak());
    }
    let board = app.game.pos().board();
    let count = |c, role| (board.by_color(c) & board.by_role(role)).count() as i32;
    let mut lead = 0;
    ui.spacing_mut().item_spacing.x = 1.0;
    for (role, start, value) in
        [(Role::Pawn, 8, 1), (Role::Knight, 2, 3), (Role::Bishop, 2, 3), (Role::Rook, 2, 5), (Role::Queen, 1, 9)]
    {
        lead += value * (count(color, role) - count(!color, role));
        for _ in 0..(start - count(!color, role)).max(0) {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
            ui.painter().circle_filled(rect.center(), 7.0, Color32::from_gray(110));
            piece_image(role.of(!color)).paint_at(ui, rect);
        }
    }
    if lead > 0 {
        ui.label(mono(format!("  +{lead}")).weak());
    }
}

/// Vertical bar showing White's winning chances.
pub fn eval_bar(app: &App, ui: &Ui, rect: Rect) {
    let Some(review) = &app.review.result else { return };
    let cursor = app.game.cursor.min(review.moves.len());
    let share = review.white_win[cursor] as f32 / 100.0;
    let flipped = app.board.flipped;
    let p = ui.painter();
    p.rect_filled(rect, 3.0, BUTTON);
    let h = rect.height() * share;
    let top = if flipped { rect.top() } else { rect.bottom() - h };
    p.rect_filled(Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), h)), 3.0, Color32::from_gray(240));
    let text = cursor.checked_sub(1).map_or("0.00".into(), |i| review.evaluation(i));
    let white_ahead = share >= 0.5;
    let (at, align) = if white_ahead != flipped {
        (rect.center_bottom() - vec2(0.0, 3.0), Align2::CENTER_BOTTOM)
    } else {
        (rect.center_top() + vec2(0.0, 3.0), Align2::CENTER_TOP)
    };
    let ink = if white_ahead { Color32::BLACK } else { Color32::WHITE };
    p.text(at, align, text, FontId::monospace(9.0), ink);
}

/// Advantage area, playhead and a dot on the baseline for each notable move.
fn graph(ui: &mut Ui, review: &Review, cursor: usize, height: f32) -> Option<usize> {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, BUTTON);
    let n = review.white_win.len().saturating_sub(1).max(1);
    let x = |i: usize| rect.left() + rect.width() * i as f32 / n as f32;
    let points: Vec<_> = review
        .white_win
        .iter()
        .enumerate()
        .map(|(i, &w)| pos2(x(i), rect.bottom() - rect.height() * w as f32 / 100.0))
        .collect();
    let mut area = egui::Mesh::default();
    for pair in points.windows(2) {
        let v = area.vertices.len() as u32;
        for p in [pair[0], pair[1], pos2(pair[1].x, rect.bottom()), pos2(pair[0].x, rect.bottom())] {
            area.colored_vertex(p, Color32::from_gray(225));
        }
        area.add_triangle(v, v + 1, v + 2);
        area.add_triangle(v, v + 2, v + 3);
    }
    painter.add(area);
    painter.hline(rect.x_range(), rect.center().y, Stroke::new(1.0, MUTED));
    for (i, m) in review.moves.iter().enumerate() {
        use Label::*;
        if matches!(m.label, Brilliant | Great | Inaccuracy | Mistake | Miss | Blunder) {
            painter.circle_filled(pos2(x(i + 1), rect.bottom() - 4.0), 3.0, color(m.label));
        }
    }
    painter.vline(x(cursor.min(n)), rect.y_range(), Stroke::new(2.0, Color32::from_rgb(226, 150, 80)));
    let at = response.interact_pointer_pos()?;
    Some(((at.x - rect.left()) / rect.width() * n as f32).round().clamp(0.0, n as f32) as usize)
}

/// Accuracy and label counts as White / Black.
fn summary(ui: &mut Ui, review: &Review, start: bool) {
    let pct = |a: Option<f64>| a.map_or("-".into(), |a| format!("{a:.1}"));
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label("Accuracy");
            ui.label(mono(format!("White {}", pct(review.white_accuracy))).strong());
            ui.label(mono(format!("Black {}", pct(review.black_accuracy))).strong());
        });
        egui::CollapsingHeader::new("Move counts (White / Black)").id_salt(("counts", start)).default_open(start).show(ui, |ui| {
            egui::Grid::new("counts").num_columns(6).spacing([6.0, 3.0]).show(ui, |ui| {
                use Label::*;
                let labels = [Brilliant, Great, Book, Best, Excellent, Good, Inaccuracy, Mistake, Miss, Blunder];
                for (n, l) in labels.into_iter().enumerate() {
                    let count = |w| review.moves.iter().filter(|m| m.label == l && m.white_moved == w).count();
                    icon(ui, l, 14.0);
                    ui.label(l.name());
                    ui.label(mono(format!("{} / {}", count(true), count(false))));
                    if n % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
        });
    });
}

/// The card for the current move. Returns true when Next is pressed.
fn coach(app: &mut App, ui: &mut Ui) -> bool {
    let Some(review) = &app.review.result else { return false };
    let cursor = app.game.cursor.min(review.moves.len());
    let mut next = false;
    let mut toggle = false;
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let Some(i) = cursor.checked_sub(1) else {
            ui.label("Review ready.");
            next = primary(ui, "Start review");
            return;
        };
        let m = &review.moves[i];
        let (verdict, why) = match m.label {
            Label::Book => ("is a book move", "A known opening move."),
            Label::Brilliant => ("is brilliant", "A strong piece sacrifice."),
            Label::Great => ("is a great move", "The one move that clearly stands out."),
            Label::Best => ("is best", "The engine's first choice."),
            Label::Excellent => ("is excellent", "Almost as strong as the best move."),
            Label::Good => ("is good", "Solid, with a slightly better option."),
            Label::Inaccuracy => ("is an inaccuracy", "Gives up a little of your winning chances."),
            Label::Mistake => ("is a mistake", "Gives up a clear share of your winning chances."),
            Label::Miss => ("is a miss", "The opponent's error goes unpunished."),
            Label::Blunder => ("is a blunder", "Throws away a lot of your winning chances."),
        };
        ui.horizontal(|ui| {
            icon(ui, m.label, 22.0);
            ui.label(RichText::new(format!("{} {verdict}", m.san)).size(15.0).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(mono(review.evaluation(i)).strong().background_color(ACTIVE));
            });
        });
        ui.add(egui::Label::new(RichText::new(why).weak()).truncate());
        ui.horizontal(|ui| {
            if let Some(best) = m.best.as_ref().filter(|b| **b != m.san) {
                let shown = app.review.show_best == Some(cursor);
                let text = if shown { "Hide best".to_string() } else { format!("Show best: {best}") };
                toggle = ui.button(text).clicked();
            }
            next = primary(ui, "Next");
        });
    });
    if toggle {
        app.review.show_best = if app.review.show_best == Some(cursor) { None } else { Some(cursor) };
    }
    next
}

/// Paired move rows. Tooltips open beside the sidebar so they never cover a move.
fn move_table(ui: &mut Ui, review: &Review, cursor: usize, follow: bool) -> Option<usize> {
    let mut jump = None;
    let game = &review.input.game;
    egui::ScrollArea::vertical().id_salt("moves").auto_shrink([false, false]).show(ui, |ui| {
        let width = ((ui.available_width() - 34.0 - 2.0 * ui.spacing().item_spacing.x) / 2.0).floor();
        let edges = ui.max_rect().x_range();
        let mut i = 0;
        while i < review.moves.len() {
            ui.horizontal(|ui| {
                ui.add_sized([34.0, 26.0], egui::Label::new(mono(format!("{}.", game.pos_at(i).fullmoves())).weak()));
                for white in [true, false] {
                    if !review.moves.get(i).is_some_and(|m| m.white_moved == white) {
                        ui.allocate_space(vec2(width, 26.0));
                        continue;
                    }
                    let (rect, response) = ui.allocate_exact_size(vec2(width, 26.0), Sense::click());
                    let m = &review.moves[i];
                    if cursor == i + 1 || response.hovered() {
                        ui.painter().rect_filled(rect, 4.0, if cursor == i + 1 { ACTIVE } else { BUTTON });
                    }
                    let mid = rect.left_center();
                    piece_icon(ui, game, i, Rect::from_center_size(mid + vec2(15.0, 0.0), Vec2::splat(20.0)));
                    ui.painter().text(mid + vec2(33.0, 0.0), Align2::LEFT_CENTER, &m.san, FontId::proportional(14.0), TEXT);
                    badge(ui.painter(), rect.right_center() - vec2(12.0, 0.0), 8.0, m.label);
                    if follow && cursor == i + 1 {
                        response.scroll_to_me(None);
                    }
                    if response.clicked() {
                        jump = Some(i + 1);
                    }
                    let mut tip = egui::Tooltip::for_enabled(&response);
                    tip.popup = tip.popup.anchor(Rect::from_x_y_ranges(edges, rect.y_range())).align(egui::RectAlign::LEFT).gap(14.0);
                    tip.show(|ui| {
                        ui.label(m.label.name());
                    });
                    i += 1;
                }
            });
        }
    });
    jump
}

#[derive(Clone, Copy)]
enum Icon {
    First,
    Back,
    Play,
    Pause,
    Forward,
    Last,
}

/// A button with a drawn icon, so that it looks the same with every font.
fn icon_button(ui: &mut Ui, icon: Icon, width: f32) -> bool {
    let response = ui.add_sized([width, 32.0], egui::Button::new(""));
    let (p, c) = (ui.painter(), response.rect.center());
    let white = Color32::from_gray(230);
    let pen = Stroke::new(3.0, white);
    let line = |a: (f32, f32), b: (f32, f32)| p.line_segment([c + vec2(a.0, a.1), c + vec2(b.0, b.1)], pen);
    // `dir` is -1 for an arrow head that points left and 1 for right.
    let chevron = |x: f32, dir: f32| {
        line((x - 3.5 * dir, -7.0), (x + 3.5 * dir, 0.0));
        line((x + 3.5 * dir, 0.0), (x - 3.5 * dir, 7.0));
    };
    match icon {
        Icon::First => {
            line((-6.0, -7.0), (-6.0, 7.0));
            chevron(3.0, -1.0);
        }
        Icon::Back => chevron(0.0, -1.0),
        Icon::Forward => chevron(0.0, 1.0),
        Icon::Last => {
            chevron(-3.0, 1.0);
            line((6.0, -7.0), (6.0, 7.0));
        }
        Icon::Play => {
            let points = vec![c + vec2(-5.0, -8.0), c + vec2(8.0, 0.0), c + vec2(-5.0, 8.0)];
            p.add(Shape::convex_polygon(points, white, Stroke::NONE));
        }
        Icon::Pause => {
            for x in [-5.0, 5.0] {
                p.rect_filled(Rect::from_center_size(c + vec2(x, 0.0), vec2(5.0, 16.0)), 1.0, white);
            }
        }
    }
    response.clicked()
}

/// Large playback buttons, including autoplay.
fn controls(app: &mut App, ui: &mut Ui) {
    let id = egui::Id::unique("review_autoplay");
    let now = ui.input(|i| i.time);
    let mut next: Option<f64> = ui.data(|d| d.get_temp(id)).flatten();
    let end = app.game.plies.len();
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 4.0 * ui.spacing().item_spacing.x) / 5.0;
        if icon_button(ui, Icon::First, width) {
            (app.game.cursor, next) = (0, None);
        }
        if icon_button(ui, Icon::Back, width) {
            app.game.back();
            next = None;
        }
        let play = if next.is_some() { Icon::Pause } else { Icon::Play };
        if icon_button(ui, play, width) {
            next = next.is_none().then_some(now);
        }
        if icon_button(ui, Icon::Forward, width) {
            app.game.forward();
            next = None;
        }
        if icon_button(ui, Icon::Last, width) {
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

/// Chess.com games and PGN loading, hidden once a game is on the board.
fn import(app: &mut App, ui: &mut Ui, open: egui::Id) {
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let field = ui.add(
                egui::TextEdit::singleline(&mut app.save.cc_user).hint_text("Chess.com username").desired_width(150.0),
            );
            if field.lost_focus() {
                app.dirty = true;
            }
            let ready = app.review.games_wait.is_none() && !app.save.cc_user.trim().is_empty();
            if ui.add_enabled(ready, egui::Button::new("Fetch games")).clicked() {
                app.fetch_games();
            }
        });
        if ui.button("Load PGN").clicked() {
            app.load_pgn_dialog();
            ui.data_mut(|d| d.insert_temp(open, false));
        }
        let mut chosen = None;
        egui::ScrollArea::vertical().id_salt("games").max_height(150.0).show(ui, |ui| {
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
                    chosen = Some(i);
                }
            }
        });
        if let Some(i) = chosen {
            app.open_fetched(i);
            ui.data_mut(|d| d.insert_temp(open, false));
        }
    });
}

pub fn panel(app: &mut App, ui: &mut Ui) {
    style(ui);
    let drawer = egui::Id::unique("review_import");
    let mut open = ui.data(|d| d.get_temp(drawer)).unwrap_or(app.game.plies.is_empty());
    let opening = app.review.result.as_ref().and_then(|r| r.moves.iter().rev().find_map(|m| m.opening.clone()));
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.selectable_label(open, "Import / Games").clicked() {
                open = !open;
                ui.data_mut(|d| d.insert_temp(drawer, open));
            }
            ui.label(mono(&app.review.result_tag).weak());
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let title = opening.unwrap_or_else(|| "Game review".into());
                ui.add(egui::Label::new(RichText::new(title).strong()).truncate());
            });
        });
    });
    if !app.review.status.is_empty() {
        ui.label(RichText::new(&app.review.status).weak());
    }
    if open {
        import(app, ui, drawer);
    }
    if let Some((_, done, total)) = app.review.running {
        ui.add(egui::ProgressBar::new(done as f32 / total.max(1) as f32).text(format!("{done} / {total}")));
        if ui.button("Cancel").clicked() {
            app.cancel_review();
        }
    }

    let height = (ui.available_height() * 0.11).clamp(44.0, 80.0);
    let mut jump = None;
    let mut save = false;
    let bare = Frame::new().inner_margin(Margin { bottom: 6, top: 4, ..Margin::ZERO });
    egui::Panel::bottom("review_bottom").frame(bare).show_separator_line(false).show(ui, |ui| {
        if let Some(review) = &app.review.result {
            jump = graph(ui, review, app.game.cursor, height);
        }
        controls(app, ui);
        ui.horizontal(|ui| {
            if ui.small_button("Flip").clicked() {
                app.board.flipped = !app.board.flipped;
            }
            if let Some(review) = &app.review.result {
                save = ui.small_button("Save CSV").clicked();
                if ui.small_button("Copy").clicked() {
                    ui.ctx().copy_text(review.to_tsv());
                }
            }
        });
        egui::CollapsingHeader::new("Engine lines and database").show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("engine").max_height(140.0).show(ui, |ui| engine_box(app, ui));
        });
    });

    if let Some(review) = &app.review.result {
        summary(ui, review, app.game.cursor == 0);
        if coach(app, ui) {
            jump = Some(app.game.cursor + 1);
        }
    } else if !app.game.plies.is_empty() && app.review.running.is_none() && primary(ui, "Review game") {
        app.start_review();
    }
    if let Some(j) = jump {
        app.game.cursor = j.min(app.game.plies.len());
    }
    if let Some(review) = &app.review.result {
        let cursor = app.game.cursor;
        let seen = egui::Id::unique("review_cursor");
        let follow = ui.data(|d| d.get_temp::<usize>(seen)) != Some(cursor);
        ui.data_mut(|d| d.insert_temp(seen, cursor));
        if let Some(j) = move_table(ui, review, cursor, follow) {
            app.game.cursor = j;
        }
    } else {
        egui::ScrollArea::vertical().id_salt("plain").show(ui, |ui| move_list(app, ui));
    }
    if save {
        app.save_csv();
    }
}
