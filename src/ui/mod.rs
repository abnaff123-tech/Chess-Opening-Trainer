//! Window layout, menu and keyboard.

mod background;
mod bot;
mod catalogue;
mod course;
mod explorer;
mod free_play;
mod icons;
pub mod board;
mod menu;
mod openings;
mod panels;
mod pass_play;
mod review;
pub mod theme;
mod widgets;

use egui::{Frame, Key, Margin, RichText};
use shakmaty::{Color, Position};

use crate::app::{App, Mode, OpeningView};
use board::{Arrow, BLUE, ORANGE, OTHER, Scene};

pub const NO_ENGINE: &str = "Stockfish was not found next to the app or in bin/. See the README.";

pub fn keyboard(app: &mut App, ctx: &egui::Context) {
    // Text fields keep Home, End and the arrows.
    if ctx.text_edit_focused() {
        return;
    }
    let pressed = |k: Key| ctx.input(|i| i.key_pressed(k));
    if pressed(Key::Escape) {
        if app.mode != Mode::Menu {
            app.theme_menu = false;
            app.menu_index = 0;
            app.set_mode(Mode::Menu);
        } else if app.previous_mode != Mode::Menu {
            app.mode = app.previous_mode;
        }
        return;
    }
    match app.mode {
        Mode::Menu => {
            if pressed(Key::ArrowDown) {
                app.menu_keyboard = true;
                app.menu_index = (app.menu_index + 1) % menu::len(app);
            }
            if pressed(Key::ArrowUp) {
                app.menu_keyboard = true;
                app.menu_index = (app.menu_index + menu::len(app) - 1) % menu::len(app);
            }
            // Only what is visibly selected can be chosen with Enter.
            if pressed(Key::Enter) && !std::mem::replace(&mut app.menu_keyboard, true) {
            } else if pressed(Key::Enter) {
                menu::choose(app, ctx, app.menu_index);
            }
        }
        Mode::FreePlay => {
            if pressed(Key::ArrowLeft) {
                app.game.back();
            }
            if pressed(Key::ArrowRight) {
                app.game.forward();
            }
        }
        Mode::Openings if matches!(app.openings.view, OpeningView::Learn { .. }) => {
            if pressed(Key::ArrowLeft) {
                app.game.back();
            }
            if pressed(Key::ArrowRight) {
                app.learn_forward();
            }
        }
        Mode::Review => {
            if pressed(Key::ArrowLeft) {
                app.game.back();
            }
            if pressed(Key::ArrowRight) {
                app.game.forward();
            }
            if pressed(Key::Home) {
                app.game.cursor = 0;
            }
            if pressed(Key::End) {
                app.game.cursor = app.game.plies.len();
            }
        }
        _ => {}
    }
}

fn scene_arrows(app: &App) -> (Vec<Arrow>, Option<shakmaty::Square>) {
    let mut arrows = Vec::new();
    let mut hint = None;
    let arrow = |m: shakmaty::Move, color| {
        m.from().map(|from| Arrow { from, to: crate::chess::target_square(m), color })
    };
    // Free play shows the first move of each engine line while the engine is on.
    if app.mode == Mode::FreePlay
        && app.analysis.on
        && app.analysis.key == Some((crate::chess::key_of(app.game.pos()), app.game.cursor))
    {
        // The best move is drawn last, on top of the others.
        for (i, line) in app.analysis.lines.iter().enumerate().rev() {
            let first = line.pv.first().and_then(|uci| crate::chess::uci_move(app.game.pos(), uci));
            arrows.extend(first.and_then(|m| arrow(m, if i == 0 { ORANGE } else { OTHER })));
        }
    }
    if app.mode != Mode::Openings {
        return (arrows, hint);
    }
    match &app.openings.view {
        OpeningView::Learn { opening, line } => {
            let o = &app.openings.all[*opening];
            let main = o.lines[*line].moves.get(app.game.cursor).copied();
            let sans = (0..app.game.cursor)
                .map(|i| crate::chess::plain_san(app.game.pos_at(i), app.game.plies[i].mv));
            if let Some(node) = o.node_at(sans) {
                for &child in &o.tree.nodes[node].children {
                    let m = crate::chess::san_move(app.game.pos(), &o.tree.nodes[child].san);
                    if let Some(m) = m.filter(|&m| Some(m) != main) {
                        arrows.extend(arrow(m, BLUE));
                    }
                }
            }
            arrows.extend(main.and_then(|m| arrow(m, ORANGE)));
        }
        OpeningView::Drill(d) => {
            if let Some(m) = app.expected_move()
                && app.game.pos().turn() == app.openings.all[d.opening].color
            {
                match d.wrong {
                    0 => {}
                    1 => hint = m.from(),
                    _ => arrows.extend(arrow(m, ORANGE)),
                }
            }
        }
        OpeningView::List | OpeningView::Course { .. } => {}
    }
    (arrows, hint)
}

/// Board with player strips above and below and the eval bar on its left.
fn review_board(app: &mut App, ui: &mut egui::Ui) {
    let area = ui.available_rect_before_wrap();
    let (strip, bar, gap) = (28.0, 28.0, 8.0);
    let side = (area.height() - 2.0 * (strip + gap)).min(area.width() - bar - gap).max(160.0).floor();
    let min = area.center() - egui::vec2(side + bar + gap, side + 2.0 * (strip + gap)) / 2.0;
    let board = egui::Rect::from_min_size(min + egui::vec2(bar + gap, strip + gap), egui::Vec2::splat(side));
    let (top, bottom) = if app.board.flipped { (Color::White, Color::Black) } else { (Color::Black, Color::White) };
    for (color, y) in [(top, board.top() - strip - gap), (bottom, board.bottom() + gap)] {
        let row = egui::Rect::from_min_size(egui::pos2(board.left(), y), egui::vec2(side, strip));
        let layout = egui::Layout::left_to_right(egui::Align::Center);
        ui.scope_builder(egui::UiBuilder::new().max_rect(row).layout(layout), |ui| {
            review::player_strip(app, ui, color);
            if color == top {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Menu").clicked() {
                        app.set_mode(Mode::Menu);
                    }
                });
            }
        });
    }
    let left = egui::Rect::from_min_size(egui::pos2(min.x, board.top()), egui::vec2(bar, side));
    review::eval_bar(app, ui, left);

    // "Show best" draws the position before the move, with the engine's choice.
    let cursor = app.game.cursor;
    let best = app.review.show_best.filter(|&c| c == cursor && c > 0).and_then(|c| {
        let san = app.review.result.as_ref()?.moves.get(c - 1)?.best.clone()?;
        crate::chess::san_move(app.game.pos_at(c - 1), &san)
    });
    let pos = match best {
        Some(_) => app.game.pos_at(cursor - 1).clone(),
        None => app.game.pos().clone(),
    };
    let ends = |m: shakmaty::Move| m.from().map(|f| (f, crate::chess::target_square(m)));
    let last = if best.is_some() { None } else { app.game.last_move().and_then(ends) };
    let arrows = best.and_then(ends).map(|(from, to)| Arrow { from, to, color: ORANGE }).into_iter().collect();
    let badge = app.review.result.as_ref().and_then(|r| {
        let m = r.moves.get(cursor.checked_sub(1)?)?;
        Some((last?.1, m.label))
    });
    let interactive = app.review.running.is_none() && best.is_none();
    let scene = Scene { pos: &pos, last, arrows, hint: None, badge, interactive };
    let palette = app.save.theme.palette();
    let chosen = ui
        .scope_builder(egui::UiBuilder::new().max_rect(board), |ui| board::show(ui, &mut app.board, scene, &palette))
        .inner;
    if let Some((from, to, promotion)) = chosen {
        app.board_move(from, to, promotion);
    }
}

fn board_area(app: &mut App, ui: &mut egui::Ui) {
    if app.mode == Mode::Review {
        return review_board(app, ui);
    }
    ui.horizontal(|ui| {
        if ui.button("Menu").clicked() {
            app.set_mode(Mode::Menu);
        }
        let side = if app.game.pos().turn() == Color::White { "White" } else { "Black" };
        ui.label(format!("Move {}  |  {side} to move", app.game.pos().fullmoves()));
        if ui.button("Flip board").clicked() {
            app.board.flipped = !app.board.flipped;
        }
        if let Some(result) = app.game.result_text() {
            ui.label(RichText::new(result).strong());
        }
    });
    ui.add_space(6.0);
    play_board(app, ui);
}

/// The interactive board for every mode but Review.
fn play_board(app: &mut App, ui: &mut egui::Ui) {
    let interactive = match app.mode {
        Mode::Bot => {
            app.bot.active
                && app.game.cursor == app.game.plies.len()
                && app.game.pos().turn() == app.bot.human
                && app.game.result_text().is_none()
        }
        Mode::Review => app.review.running.is_none(),
        Mode::Openings => match &app.openings.view {
            OpeningView::Learn { .. } => true,
            OpeningView::Drill(d) => {
                !app.openings.finished && app.game.pos().turn() == app.openings.all[d.opening].color
            }
            OpeningView::List | OpeningView::Course { .. } => false,
        },
        Mode::PassAndPlay => app.game.result_text().is_none(),
        _ => true,
    };
    if app.mode == Mode::PassAndPlay && app.auto_flip {
        app.board.flipped = app.game.pos().turn() == Color::Black;
    }

    let (arrows, hint) = scene_arrows(app);
    let pos = app.game.pos().clone();
    let last = app.game.last_move().and_then(|m| m.from().map(|f| (f, crate::chess::target_square(m))));
    let palette = app.save.theme.palette();
    let badge = app.review.result.as_ref().filter(|_| app.mode == Mode::Review).and_then(|r| {
        let m = r.moves.get(app.game.cursor.checked_sub(1)?)?;
        Some((last?.1, m.label))
    });
    let scene = Scene { pos: &pos, last, arrows, hint, badge, interactive };
    let chosen = ui
        .vertical_centered(|ui| board::show(ui, &mut app.board, scene, &palette))
        .inner;
    if let Some((from, to, promotion)) = chosen {
        app.board_move(from, to, promotion);
    }
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let theme = app.save.theme;
    background::draw(ui, theme, app.mode == Mode::Menu);
    // The low-end profile drops most of the animation.
    background::decorations(ui, theme, app.settings.review_depth <= 14);
    let clear = Frame::new().inner_margin(Margin::same(8));
    if app.mode == Mode::Menu {
        egui::CentralPanel::default().frame(clear).show(ui, |ui| {
            if let Some(n) = &app.notice {
                ui.colored_label(egui::Color32::LIGHT_RED, n);
            }
            menu::show(app, ui);
        });
        return;
    }
    if app.mode == Mode::Openings {
        egui::CentralPanel::default().frame(clear).show(ui, |ui| match app.openings.view {
            OpeningView::List => catalogue::show(app, ui),
            _ => course::show(app, ui),
        });
        return;
    }
    if app.mode == Mode::FreePlay {
        egui::CentralPanel::default().frame(clear).show(ui, |ui| course::layout(app, ui, (4, 0), free_play::panel));
        return;
    }
    if app.mode == Mode::PassAndPlay {
        egui::CentralPanel::default().frame(clear).show(ui, |ui| course::layout(app, ui, (5, 0), pass_play::panel));
        return;
    }
    if app.mode == Mode::Bot {
        egui::CentralPanel::default().frame(clear).show(ui, |ui| course::layout(app, ui, (6, 0), bot::panel));
        return;
    }
    // Only Review is left.
    // A window taller than the monitor would hide the bottom controls.
    let screen = ui.ctx().content_rect();
    let monitor = ui.ctx().input(|i| i.viewport().monitor_size);
    if monitor.is_some_and(|m| screen.height() > m.y) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(true));
    }
    let width = (screen.width() * 0.28).clamp(320.0, 440.0);
    let side = Frame::new().fill(theme::review_tokens::BG).inner_margin(Margin::same(10));
    egui::Panel::right("side").frame(side).resizable(false).exact_size(width).show(ui, |ui| {
        if let Some(n) = app.notice.clone() {
            ui.colored_label(egui::Color32::LIGHT_RED, n);
        }
        review::panel(app, ui);
    });
    egui::CentralPanel::default().frame(clear).show(ui, |ui| board_area(app, ui));
}
