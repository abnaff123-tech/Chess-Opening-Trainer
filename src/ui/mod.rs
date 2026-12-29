//! Window layout, menu and keyboard.

pub mod board;
mod openings;
mod panels;
mod review;
pub mod theme;

use egui::{Key, RichText};
use shakmaty::{Color, Position};

use crate::app::{App, Mode, OpeningView};
use board::{Arrow, BLUE, ORANGE, Scene};

pub const NO_ENGINE: &str = "Stockfish was not found next to the app or in bin/. See the README.";

const MENU: [(&str, Option<Mode>); 7] = [
    ("Free play", Some(Mode::FreePlay)),
    ("Play bot", Some(Mode::Bot)),
    ("Review", Some(Mode::Review)),
    ("Openings", Some(Mode::Openings)),
    ("Pass and play", Some(Mode::PassAndPlay)),
    ("Theme", None),
    ("Quit", None),
];

fn choose(app: &mut App, ctx: &egui::Context, index: usize) {
    match MENU[index] {
        (_, Some(mode)) => app.set_mode(mode),
        ("Theme", _) => {
            let next = theme::Theme::ALL.iter().position(|&t| t == app.save.theme).map_or(0, |i| i + 1);
            app.save.theme = theme::Theme::ALL[next % theme::Theme::ALL.len()];
            app.save.theme.apply(ctx);
            app.dirty = true;
        }
        _ => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
    }
}

pub fn keyboard(app: &mut App, ctx: &egui::Context) {
    // Text fields keep Home, End and the arrows.
    if ctx.text_edit_focused() {
        return;
    }
    let pressed = |k: Key| ctx.input(|i| i.key_pressed(k));
    if pressed(Key::Escape) {
        if app.mode != Mode::Menu {
            app.set_mode(Mode::Menu);
        } else if app.previous_mode != Mode::Menu {
            app.mode = app.previous_mode;
        }
        return;
    }
    match app.mode {
        Mode::Menu => {
            if pressed(Key::ArrowDown) {
                app.menu_index = (app.menu_index + 1) % MENU.len();
            }
            if pressed(Key::ArrowUp) {
                app.menu_index = (app.menu_index + MENU.len() - 1) % MENU.len();
            }
            if pressed(Key::Enter) {
                choose(app, ctx, app.menu_index);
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

fn menu(app: &mut App, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    ui.vertical_centered(|ui| {
        ui.add_space(60.0);
        ui.label(RichText::new("Chess Opening Trainer").size(34.0).strong());
        ui.add_space(24.0);
        for (i, (name, _)) in MENU.iter().enumerate() {
            let text = if *name == "Theme" {
                format!("Theme: {}", app.save.theme.name())
            } else {
                name.to_string()
            };
            let button = egui::Button::new(RichText::new(text).size(20.0))
                .selected(app.menu_index == i)
                .min_size(egui::vec2(280.0, 40.0));
            if ui.add(button).clicked() {
                app.menu_index = i;
                choose(app, &ctx, i);
            }
            ui.add_space(6.0);
        }
        ui.add_space(12.0);
        ui.weak("Up and Down to move, Enter to choose, Esc to go back");
    });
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
    let scene = Scene { pos: &pos, last, arrows, hint, interactive };
    let chosen = ui
        .vertical_centered(|ui| board::show(ui, &mut app.board, scene, &palette))
        .inner;
    if let Some((from, to, promotion)) = chosen {
        app.board_move(from, to, promotion);
    }
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let fill = egui::Frame::central_panel(ui.style());
    if app.mode == Mode::Menu {
        egui::CentralPanel::default().frame(fill).show(ui, |ui| {
            if let Some(n) = &app.notice {
                ui.colored_label(egui::Color32::LIGHT_RED, n);
            }
            menu(app, ui);
        });
        return;
    }
    let width = (ui.available_width() * 0.34).clamp(290.0, 420.0);
    egui::Panel::right("side").resizable(false).exact_size(width).show(ui, |ui| {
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
    egui::CentralPanel::default().frame(fill).show(ui, |ui| board_area(app, ui));
}
