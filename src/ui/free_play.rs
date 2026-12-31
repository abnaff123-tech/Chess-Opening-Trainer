//! Free play sidebar: header, navigation, engine and database, explorer.
//! Learn shares the last two.

use egui::{CursorIcon, FontId, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use shakmaty::{Color, Position};

use super::{
    explorer,
    icons::{self, Icon},
    menu,
    panels::{move_list, score_text},
    theme::{Palette, Theme},
    widgets,
};
use crate::{
    app::{App, DbSource, Mode},
    chess::{san_of, uci_move},
    engine::profile::Profile,
};

const LABEL: f32 = 84.0;

/// A themed card that grows to fit what is put in it.
pub(super) fn card(ui: &mut Ui, theme: Theme, p: &Palette, add: impl FnOnce(&mut Ui)) {
    let slot = ui.painter().add(Shape::Noop);
    let rect = egui::Frame::new()
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        })
        .response
        .rect;
    ui.painter().set(slot, Shape::Vec(menu::shapes(rect, theme, p, false)));
}

fn header(app: &mut App, ui: &mut Ui, theme: Theme, p: &Palette) {
    ui.label(widgets::title(theme, p, "Free play", 26.0));
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if widgets::button(ui, "New game", theme, p, true) {
            app.new_game();
        }
        if widgets::button(ui, "Load PGN", theme, p, false) {
            app.load_pgn_dialog();
        }
    });
    if !app.review.status.is_empty() {
        ui.label(RichText::new(&app.review.status).size(12.0).color(p.muted));
    }
    if !app.game.plies.is_empty() {
        ui.add_space(6.0);
        egui::ScrollArea::vertical().id_salt("moves").max_height(96.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            move_list(app, ui);
        });
    }
}

/// First, back, forward and last, joined into one bar.
fn navigation(app: &mut App, ui: &mut Ui, theme: Theme, p: &Palette) {
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
    let corner = widgets::radius(theme);
    ui.painter().rect_filled(bar, corner, p.panel);
    let width = bar.width() / 4.0;
    let buttons = [
        (Icon::First, "First move"),
        (Icon::Back, "Back"),
        (Icon::Forward, "Forward"),
        (Icon::Last, "Last move"),
    ];
    for (i, (icon, tip)) in buttons.into_iter().enumerate() {
        let part = Rect::from_min_size(pos2(bar.left() + width * i as f32, bar.top()), vec2(width, bar.height()));
        let response = ui
            .interact(part, ui.scope_id().with(("nav", i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if response.hovered() {
            ui.painter().rect_filled(part.shrink(3.0), corner, p.accent.gamma_multiply(0.22));
        }
        if i > 0 {
            ui.painter().vline(part.left(), part.y_range().shrink(8.0), Stroke::new(1.0, p.edge));
        }
        let ink = if response.hovered() { p.accent } else { p.ink };
        icons::paint(ui.painter(), part.center(), icon, ink, 0.85);
        if response.on_hover_text(tip).clicked() {
            match i {
                0 => app.game.cursor = 0,
                1 => app.game.back(),
                2 => app.game.forward(),
                _ => app.game.cursor = app.game.plies.len(),
            }
        }
    }
    ui.painter().rect_stroke(bar, corner, Stroke::new(1.0, p.edge), StrokeKind::Inside);
}

/// A label in a fixed column, so the controls of both rows line up.
fn row(ui: &mut Ui, p: &Palette, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        let (at, _) = ui.allocate_exact_size(vec2(LABEL, 28.0), Sense::hover());
        let font = FontId::proportional(14.0);
        ui.painter().text(at.left_center(), egui::Align2::LEFT_CENTER, label, font, p.ink);
        add(ui);
    });
}

pub(super) fn switch(ui: &mut Ui, on: &mut bool, p: &Palette) {
    let (rect, response) = ui.allocate_exact_size(vec2(38.0, 20.0), Sense::click());
    if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        *on = !*on;
    }
    let fill = if *on { p.primary } else { p.button };
    ui.painter().rect(rect, 10.0, fill, Stroke::new(1.0, p.line), StrokeKind::Inside);
    let x = if *on { rect.right() - 10.0 } else { rect.left() + 10.0 };
    let knob = if *on { p.primary_ink } else { p.muted };
    ui.painter().circle_filled(pos2(x, rect.center().y), 7.0, knob);
}

fn engine(app: &mut App, ui: &mut Ui, p: &Palette) {
    row(ui, p, "Engine", |ui| {
        let mut perf = app.save.perf;
        egui::ComboBox::from_id_salt("profile").width(150.0).selected_text(perf.name()).show_ui(ui, |ui| {
            for profile in Profile::ALL {
                ui.selectable_value(&mut perf, profile, profile.name());
            }
        });
        if perf != app.save.perf {
            app.set_profile(perf);
        }
        switch(ui, &mut app.analysis.on, p);
        if app.analysis.on && app.analysis.depth > 0 {
            ui.label(RichText::new(format!("depth {}", app.analysis.depth)).size(12.0).color(p.muted));
        }
    });
    if let Some(e) = &app.analysis.error {
        ui.colored_label(egui::Color32::LIGHT_RED, e);
    }
    if !app.analysis.on {
        return;
    }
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
            ui.label(RichText::new(score_text(line.score, white)).monospace().strong().color(p.accent));
            ui.label(RichText::new(text).color(p.ink));
        });
    }
}

fn source_name(s: DbSource) -> &'static str {
    match s {
        DbSource::Off => "Off",
        DbSource::Masters => "Lichess masters",
        DbSource::Players => "Lichess players",
        DbSource::MyPgn => "My PGN file",
    }
}

/// The database choice, and whatever it needs: a PGN file or a token.
fn database(app: &mut App, ui: &mut Ui, theme: Theme, p: &Palette) {
    row(ui, p, "Database", |ui| {
        let selected = source_name(app.db.source);
        egui::ComboBox::from_id_salt("database").width(150.0).selected_text(selected).show_ui(ui, |ui| {
            for s in [DbSource::Off, DbSource::Masters, DbSource::Players, DbSource::MyPgn] {
                ui.selectable_value(&mut app.db.source, s, source_name(s));
            }
        });
    });
    match app.db.source {
        DbSource::Off => {}
        DbSource::MyPgn => {
            if widgets::button(ui, "Choose PGN file", theme, p, false) {
                app.choose_pgn_database();
            }
        }
        _ if app.db.token_saved && app.db.editing.is_none() => {
            ui.horizontal(|ui| {
                let (mark, _) = ui.allocate_exact_size(vec2(12.0, 14.0), Sense::hover());
                icons::paint(ui.painter(), mark.center(), Icon::Check, p.accent, 0.7);
                ui.label(RichText::new("API key saved ·").size(12.0).color(p.muted));
                if ui.link(RichText::new("Edit").size(12.0)).clicked() {
                    app.db.editing = Some(app.db.token.clone());
                }
            });
        }
        _ => {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.db.token)
                        .password(true)
                        .hint_text("Lichess token")
                        .margin(vec2(8.0, 7.0))
                        .desired_width(ui.available_width() - 130.0),
                );
                if widgets::button(ui, "Save token", theme, p, true) {
                    app.save_token();
                }
            });
            ui.horizontal(|ui| {
                if ui.link("Create a token").clicked() {
                    let _ = open::that("https://lichess.org/account/oauth/token");
                }
                // Cancelling puts the saved token back.
                if app.db.editing.is_some()
                    && ui.link("Cancel").clicked()
                    && let Some(old) = app.db.editing.take()
                {
                    app.db.token = old;
                }
            });
        }
    }
    // While there is no table, the explorer card shows the status itself.
    if app.db.source != DbSource::Off && app.db.data.is_some() && !app.db.status.is_empty() {
        ui.label(RichText::new(&app.db.status).size(12.0).color(p.muted));
    }
}

/// Drop-downs and text boxes take the theme's shape and accent.
fn style(ui: &mut Ui, theme: Theme, p: &Palette) {
    let visuals = ui.visuals_mut();
    for w in [&mut visuals.widgets.inactive, &mut visuals.widgets.hovered, &mut visuals.widgets.open] {
        w.corner_radius = widgets::radius(theme);
    }
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.accent.gamma_multiply(0.5));
    ui.spacing_mut().interact_size.y = 28.0;
    ui.spacing_mut().item_spacing.y = 10.0;
}

/// The engine and database card with the explorer below it; also used by Learn.
pub(super) fn analysis(app: &mut App, ui: &mut Ui, theme: Theme, p: &Palette) {
    style(ui, theme, p);
    card(ui, theme, p, |ui| {
        engine(app, ui, p);
        database(app, ui, theme, p);
    });
    // The explorer takes the rest of the column.
    let height = (ui.available_height() - 32.0).max(180.0);
    let mut chosen = None;
    card(ui, theme, p, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("explorer")
            .max_height(height)
            .min_scrolled_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| chosen = explorer::table(app, ui, theme, p));
    });
    if let Some(m) = chosen.and_then(|san| crate::chess::san_move(app.game.pos(), &san)) {
        match app.mode {
            Mode::Openings => app.learn_move(m),
            _ => app.play(m),
        }
    }
}

pub fn panel(app: &mut App, ui: &mut Ui) {
    let theme = app.save.theme;
    let p = theme.palette();
    style(ui, theme, &p);

    if let Some(n) = app.notice.clone() {
        ui.colored_label(egui::Color32::LIGHT_RED, n);
        if ui.small_button("Dismiss").clicked() {
            app.notice = None;
        }
    }
    card(ui, theme, &p, |ui| header(app, ui, theme, &p));
    navigation(app, ui, theme, &p);
    analysis(app, ui, theme, &p);
}
