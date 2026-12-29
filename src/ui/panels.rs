//! Side panels for free play, the bot and pass and play, and the engine box.

use egui::{RichText, Ui};
use shakmaty::{Color, Position};

use crate::{
    app::{App, BotColor, DbSource},
    chess::{san_of, uci_move},
    engine::profile::Profile,
    review::math::Score,
};

/// Numbered moves; clicking one jumps to it.
pub fn move_list(app: &mut App, ui: &mut Ui) {
    let mut jump = None;
    ui.horizontal_wrapped(|ui| {
        for (i, ply) in app.game.plies.iter().enumerate() {
            let before = app.game.pos_at(i);
            if before.turn() == Color::White {
                ui.weak(format!("{}.", before.fullmoves()));
            } else if i == 0 {
                ui.weak(format!("{}...", before.fullmoves()));
            }
            if ui.selectable_label(app.game.cursor == i + 1, &ply.san).clicked() {
                jump = Some(i + 1);
            }
        }
    });
    if let Some(j) = jump {
        app.game.cursor = j;
    }
}

pub fn playback(app: &mut App, ui: &mut Ui) {
    ui.horizontal(|ui| {
        if ui.button("|<").clicked() {
            app.game.cursor = 0;
        }
        if ui.button("<").clicked() {
            app.game.back();
        }
        if ui.button(">").clicked() {
            app.game.forward();
        }
        if ui.button(">|").clicked() {
            app.game.cursor = app.game.plies.len();
        }
    });
}

fn score_text(score: Score, white_to_move: bool) -> String {
    let sign = if white_to_move { 1 } else { -1 };
    match score {
        Score::Cp(cp) => format!("{:+.2}", (sign * cp) as f64 / 100.0),
        Score::Mate(n) => format!("{}M{}", if sign * n > 0 { "+" } else { "-" }, n.abs()),
    }
}

pub fn engine_box(app: &mut App, ui: &mut Ui) {
    ui.separator();
    ui.horizontal(|ui| {
        ui.checkbox(&mut app.analysis.on, "Engine");
        let mut perf = app.save.perf;
        egui::ComboBox::from_id_salt("profile").selected_text(perf.name()).show_ui(ui, |ui| {
            for p in Profile::ALL {
                ui.selectable_value(&mut perf, p, p.name());
            }
        });
        if perf != app.save.perf {
            app.set_profile(perf);
        }
        if app.analysis.on && app.analysis.depth > 0 {
            ui.weak(format!("depth {}", app.analysis.depth));
        }
    });
    if let Some(e) = &app.analysis.error {
        ui.colored_label(egui::Color32::LIGHT_RED, e);
    }
    if app.analysis.on {
        let white = app.game.pos().turn() == Color::White;
        for line in &app.analysis.lines {
            let mut pos = app.game.pos().clone();
            let mut text = String::new();
            for uci in line.pv.iter().take(8) {
                let Some(m) = uci_move(&pos, uci) else { break };
                text.push_str(&san_of(&pos, m));
                text.push(' ');
                pos.play_unchecked(m);
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(score_text(line.score, white)).monospace().strong());
                ui.label(text);
            });
        }
    }
    database(app, ui);
}

fn database(app: &mut App, ui: &mut Ui) {
    let name = |s: DbSource| match s {
        DbSource::Off => "Off",
        DbSource::Masters => "Lichess masters",
        DbSource::Players => "Lichess players",
        DbSource::MyPgn => "My PGN file",
    };
    ui.horizontal(|ui| {
        ui.label("Database");
        egui::ComboBox::from_id_salt("database").selected_text(name(app.db.source)).show_ui(ui, |ui| {
            for s in [DbSource::Off, DbSource::Masters, DbSource::Players, DbSource::MyPgn] {
                ui.selectable_value(&mut app.db.source, s, name(s));
            }
        });
    });
    match app.db.source {
        DbSource::Off => return,
        DbSource::MyPgn => {
            if ui.button("Choose PGN file").clicked() {
                app.choose_pgn_database();
            }
        }
        _ => {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.db.token)
                        .password(true)
                        .hint_text("Lichess token")
                        .desired_width(180.0),
                );
                if ui.button("Save token").clicked() {
                    app.save_token();
                }
            });
            if ui.link("Create a token").clicked() {
                let _ = open::that("https://lichess.org/account/oauth/token");
            }
        }
    }
    if !app.db.status.is_empty() {
        ui.weak(&app.db.status);
    }
    let mut chosen = None;
    if let Some(data) = &app.db.data {
        if data.moves.is_empty() {
            ui.weak("No games from this position.");
        }
        egui::Grid::new("explorer").striped(true).show(ui, |ui| {
            for m in data.moves.iter().take(12) {
                if ui.button(&m.san).clicked() {
                    chosen = Some(m.san.clone());
                }
                let total = m.total().max(1) as f64;
                let pct = |n: u64| 100.0 * n as f64 / total;
                ui.label(format!("{}", m.total()));
                ui.label(format!("W {:.0}%  D {:.0}%  B {:.0}%", pct(m.white), pct(m.draws), pct(m.black)));
                ui.end_row();
            }
        });
    }
    if let Some(m) = chosen.and_then(|san| crate::chess::san_move(app.game.pos(), &san)) {
        match app.mode {
            crate::app::Mode::Openings => app.learn_move(m),
            _ => app.play(m),
        }
    }
}

pub fn free_play(app: &mut App, ui: &mut Ui) {
    ui.heading("Free play");
    ui.horizontal(|ui| {
        if ui.button("New game").clicked() {
            app.new_game();
        }
        if ui.button("Load PGN").clicked() {
            app.load_pgn_dialog();
        }
    });
    if !app.review.status.is_empty() {
        ui.weak(&app.review.status);
    }
    move_list(app, ui);
    playback(app, ui);
    engine_box(app, ui);
}

pub fn bot(app: &mut App, ui: &mut Ui) {
    ui.heading("Play bot");
    let mut elo = app.save.bot_elo.unwrap_or(1200);
    if ui.add(egui::Slider::new(&mut elo, 400..=3200).text("Elo").step_by(50.0)).changed() {
        app.save.bot_elo = Some(elo);
        app.dirty = true;
    }
    ui.horizontal(|ui| {
        ui.label("You play");
        ui.selectable_value(&mut app.bot.color_choice, BotColor::White, "White");
        ui.selectable_value(&mut app.bot.color_choice, BotColor::Black, "Black");
        ui.selectable_value(&mut app.bot.color_choice, BotColor::Random, "Random");
    });
    ui.horizontal(|ui| {
        if ui.button("New game").clicked() {
            app.start_bot_game();
        }
        if ui.add_enabled(app.bot.active && app.game.cursor > 0, egui::Button::new("Undo")).clicked() {
            app.undo_bot();
        }
    });
    if !app.bot.active {
        ui.weak("Press New game to start.");
    } else if app.bot.waiting.is_some() {
        ui.weak("The bot is thinking...");
    }
    if let Some(e) = app.bot.error.clone() {
        ui.colored_label(egui::Color32::LIGHT_RED, e);
        if ui.button("Try again").clicked() {
            app.bot.error = None;
        }
    }
    ui.separator();
    move_list(app, ui);
}

pub fn pass_and_play(app: &mut App, ui: &mut Ui) {
    ui.heading("Pass and play");
    ui.checkbox(&mut app.auto_flip, "Flip the board for each player");
    ui.horizontal(|ui| {
        if ui.button("New game").clicked() {
            app.new_game();
        }
        if ui.button("Undo").clicked() {
            app.game.undo();
        }
    });
    ui.separator();
    move_list(app, ui);
}
