//! Window layout, menu and keyboard.

mod background;
pub mod board;
mod menu;
mod openings;
mod panels;
mod review;
pub mod theme;

use egui::{Frame, Key, Margin, RichText};
use shakmaty::{Color, Position};

use crate::app::{App, Mode, OpeningView};
use board::{Arrow, BLUE, ORANGE, Scene};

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
                app.menu_index = (app.menu_index + 1) % menu::len(app);
            }
            if pressed(Key::ArrowUp) {
                app.menu_index = (app.menu_index + menu::len(app) - 1) % menu::len(app);
            }
            if pressed(Key::Enter) {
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
        OpeningView::List => {}
    }
    (arrows, hint)
}

fn board_area(app: &mut App, ui: &mut egui::Ui) {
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
            OpeningView::List => false,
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
    let palette = theme.palette();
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
    let width = (ui.available_width() * 0.34).clamp(290.0, 420.0);
    let side = Frame::new().fill(palette.panel).inner_margin(Margin::same(10));
    egui::Panel::right("side").frame(side).resizable(false).exact_size(width).show(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if let Some(n) = app.notice.clone() {
                ui.colored_label(egui::Color32::LIGHT_RED, n);
                if ui.small_button("Dismiss").clicked() {
                    app.notice = None;
                }
            }
            match app.mode {
                Mode::FreePlay => panels::free_play(app, ui),
                Mode::Bot => panels::bot(app, ui),
                Mode::PassAndPlay => panels::pass_and_play(app, ui),
                Mode::Review => review::panel(app, ui),
                Mode::Openings => openings::panel(app, ui),
                Mode::Menu => {}
            }
        });
    });
    egui::CentralPanel::default().frame(clear).show(ui, |ui| board_area(app, ui));
}
