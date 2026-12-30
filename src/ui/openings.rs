//! Opening list, Learn and Drill panels.

use egui::{RichText, Ui};
use shakmaty::Color;

use super::panels::engine_box;
use crate::app::{App, OpeningView};

fn list(app: &mut App, ui: &mut Ui) {
    ui.heading("Openings");
    let now = crate::now();
    let progress = &app.save.openings;
    let due: usize = app
        .openings
        .all
        .iter()
        .map(|o| (0..o.lines.len()).filter(|&l| progress.is_due(&o.line_key(l), now)).count())
        .sum();
    let mut start_due = false;
    let mut learn = None;
    let mut drill = None;
    start_due |= ui.add_enabled(due > 0, egui::Button::new(format!("Review due ({due})"))).clicked();
    for color in [Color::White, Color::Black] {
        ui.separator();
        ui.label(RichText::new(if color == Color::White { "You play White" } else { "You play Black" }).strong());
        for (o, opening) in app.openings.all.iter().enumerate().filter(|(_, x)| x.color == color) {
            egui::CollapsingHeader::new(format!("{} ({})", opening.name, opening.lines.len()))
                .id_salt(o)
                .show(ui, |ui| {
                    for (l, line) in opening.lines.iter().enumerate() {
                        let mark = if progress.is_due(&opening.line_key(l), now) { " (due)" } else { "" };
                        ui.label(format!("{}: {}{mark}", line.group, line.name));
                        ui.horizontal(|ui| {
                            if ui.button("Learn").clicked() {
                                learn = Some((o, l));
                            }
                            if ui.button("Drill").clicked() {
                                drill = Some((o, l));
                            }
                        });
                    }
                });
        }
    }
    ui.separator();
    if ui.button("Clear saved progress").clicked() {
        app.save.openings = Default::default();
        app.dirty = true;
    }
    if let Some((o, l)) = learn {
        app.learn(o, l);
    }
    if let Some((o, l)) = drill {
        app.openings.due_queue.clear();
        app.drill(o, l);
    }
    if start_due {
        app.start_due();
    }
}

fn learn(app: &mut App, ui: &mut Ui, opening: usize, line: usize) {
    let o = &app.openings.all[opening];
    let l = &o.lines[line];
    ui.heading(&o.name);
    ui.label(format!("{}: {}", l.group, l.name));
    if ui.button("Drill this line").clicked() {
        app.drill(opening, line);
        return;
    }
    // Coach: the built-in notes for the moves played so far.
    let mut node = 0;
    let mut notes = Vec::new();
    for i in 0..app.game.cursor {
        let san = crate::chess::plain_san(app.game.pos_at(i), app.game.plies[i].mv);
        let Some(&next) = o.tree.nodes[node].children.iter().find(|&&c| o.tree.nodes[c].san == san) else {
            break;
        };
        node = next;
        if let Some(note) = &o.tree.nodes[node].note {
            let dots = if i % 2 == 0 { "." } else { "..." };
            notes.push(format!("{}{dots} {}: {note}", i / 2 + 1, app.game.plies[i].san));
        }
    }
    if !app.openings.message.is_empty() {
        ui.weak(&app.openings.message);
    }

    let mut jump = None;
    ui.horizontal_wrapped(|ui| {
        let mut pos = shakmaty::Chess::default();
        for (i, &m) in l.moves.iter().enumerate() {
            if i % 2 == 0 {
                ui.weak(format!("{}.", i / 2 + 1));
            }
            if ui.selectable_label(app.game.cursor == i + 1, crate::chess::san_of(&pos, m)).clicked() {
                jump = Some(i + 1);
            }
            shakmaty::Position::play_unchecked(&mut pos, m);
        }
    });

    // Branches from the current position.
    let sans = (0..app.game.cursor).map(|i| crate::chess::plain_san(app.game.pos_at(i), app.game.plies[i].mv));
    let branches: Vec<String> = o.node_at(sans).map_or_else(Vec::new, |n| {
        o.tree.nodes[n].children.iter().map(|&c| o.tree.nodes[c].san.clone()).collect()
    });
    let mut branch = None;
    if branches.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            ui.label("Branches:");
            for b in &branches {
                if ui.button(b).clicked() {
                    branch = Some(b.clone());
                }
            }
        });
    }

    let moves = l.moves.clone();
    ui.horizontal(|ui| {
        if ui.button("<").clicked() {
            app.game.back();
        }
        if ui.button(">").clicked() {
            app.learn_forward();
        }
    });
    if let Some(j) = jump {
        app.game = Default::default();
        for &m in &moves[..j] {
            app.game.play(m);
        }
    }
    if let Some(m) = branch.and_then(|san| crate::chess::san_move(app.game.pos(), &san)) {
        app.learn_move(m);
    }
    if !notes.is_empty() {
        ui.group(|ui| {
            egui::ScrollArea::vertical().id_salt("coach").max_height(180.0).stick_to_bottom(true).show(ui, |ui| {
                ui.set_width(ui.available_width());
                for note in &notes {
                    ui.label(note);
                }
            });
        });
    }
    engine_box(app, ui);
}

fn drill(app: &mut App, ui: &mut Ui) {
    let OpeningView::Drill(d) = &app.openings.view else { return };
    let (opening, line) = (d.opening, d.line);
    let o = &app.openings.all[opening];
    ui.heading(format!("Drill: {}", o.name));
    ui.label(format!("{}: {}", o.lines[line].group, o.lines[line].name));
    ui.add_space(8.0);
    ui.label(RichText::new(&app.openings.message).strong());
    if app.openings.finished {
        ui.horizontal(|ui| {
            if ui.button("Again").clicked() {
                app.drill(opening, line);
            }
            if !app.openings.due_queue.is_empty() && ui.button("Next due line").clicked() {
                app.next_due();
            }
        });
    } else {
        ui.horizontal(|ui| {
            if ui.button("Hint").clicked() {
                app.drill_help(1);
            }
            if ui.button("Reveal").clicked() {
                app.drill_help(2);
            }
            if ui.button("Undo").clicked() {
                app.drill_undo();
            }
        });
    }
}

pub fn panel(app: &mut App, ui: &mut Ui) {
    if !matches!(app.openings.view, OpeningView::List) && ui.button("All openings").clicked() {
        app.openings.view = OpeningView::List;
        app.openings.due_queue.clear();
        app.game = Default::default();
        app.board = Default::default();
    }
    match app.openings.view {
        OpeningView::List => list(app, ui),
        OpeningView::Learn { opening, line } => learn(app, ui, opening, line),
        OpeningView::Drill(_) => drill(app, ui),
    }
}
