//! Line list, Learn and Drill panels.

use egui::{
    Align2, FontId, Rect, RichText, Sense, Stroke, TextFormat, Ui, pos2, text::LayoutJob, vec2,
};

use super::{
    free_play,
    icons::{self, Icon},
    menu,
    theme::{Theme, hex},
    widgets,
};
use crate::app::{App, OpeningView};

const ROW: f32 = 44.0;
const GROUP_HEAD: f32 = 40.0;

/// One variation group as a card. Returns the line and whether to drill it.
fn group_card(
    app: &App,
    ui: &mut Ui,
    opening: usize,
    lines: std::ops::Range<usize>,
) -> Option<(usize, bool)> {
    let theme = app.save.theme;
    let p = theme.palette();
    let now = crate::now();
    let o = &app.openings.all[opening];
    let height = GROUP_HEAD + ROW * lines.len() as f32 + 12.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return None;
    }
    menu::frame(ui.painter(), rect, theme, &p, ui.rect_contains_pointer(rect));

    let inner = rect.shrink2(vec2(16.0, 0.0));
    // Painted, not laid out, so the cursor stays below the whole card.
    let group = &o.lines[lines.start].group;
    let group = if theme == Theme::Bleach { group.to_uppercase() } else { group.clone() };
    let font = FontId::new(16.0, theme.title_font());
    let at = pos2(inner.left(), rect.top() + GROUP_HEAD / 2.0 + 3.0);
    ui.painter().text(at, Align2::LEFT_CENTER, group, font, p.ink);

    let mut chosen = None;
    for (row, l) in lines.enumerate() {
        let top = rect.top() + GROUP_HEAD + ROW * row as f32;
        let area = Rect::from_min_size(pos2(inner.left(), top), vec2(inner.width(), ROW));
        ui.painter().hline(area.x_range(), area.top(), Stroke::new(1.0, p.edge));
        if ui.rect_contains_pointer(area) {
            let wash = area.expand2(vec2(6.0, -2.0));
            ui.painter().rect_filled(wash, widgets::radius(theme), p.accent.gamma_multiply(0.12));
        }

        let drill = Rect::from_min_size(pos2(area.right() - 56.0, area.center().y - 14.0), vec2(56.0, 28.0));
        let learn = drill.translate(vec2(-62.0, 0.0));
        if widgets::button_at(ui, learn, ("learn", l), "Learn", theme, &p, true).clicked() {
            chosen = Some((l, false));
        }
        if widgets::button_at(ui, drill, ("drill", l), "Drill", theme, &p, false).clicked() {
            chosen = Some((l, true));
        }

        // A drawn dot for a line due for review, a check for a learned one.
        let key = o.line_key(l);
        let mark = pos2(area.left() + 6.0, area.center().y);
        let indent = if app.save.openings.is_due(&key, now) {
            ui.painter().circle_filled(mark, 4.0, hex(widgets::DUE));
            18.0
        } else if app.save.openings.learned.contains(&key) {
            icons::paint(ui.painter(), mark, Icon::Check, p.accent, 0.75);
            18.0
        } else {
            0.0
        };
        let mut job = LayoutJob::default();
        job.append(&o.lines[l].name, 0.0, TextFormat::simple(FontId::proportional(13.0), p.ink));
        job.wrap.max_width = learn.left() - area.left() - indent - 8.0;
        job.wrap.max_rows = 2;
        let text = ui.painter().layout_job(job);
        ui.painter().galley(pos2(area.left() + indent, area.center().y - text.size().y / 2.0), text, p.ink);
    }
    chosen
}

fn course(app: &mut App, ui: &mut Ui, opening: usize) {
    let theme = app.save.theme;
    let p = theme.palette();
    let o = &app.openings.all[opening];
    let mastered = o.mastered(&app.save.openings, crate::now());
    let total = o.lines.len();
    ui.label(widgets::title(theme, &p, &o.name, 28.0));
    ui.label(RichText::new(&o.about).color(p.muted));
    ui.add_space(4.0);
    ui.label(RichText::new(format!("{mastered} of {total} lines mastered")).color(p.ink));
    widgets::progress(ui, mastered as f32 / total as f32, &p);
    ui.add_space(10.0);

    // Neighbouring lines of one group share a card.
    let mut groups = Vec::new();
    let mut start = 0;
    for chunk in o.lines.chunk_by(|a, b| a.group == b.group) {
        groups.push(start..start + chunk.len());
        start += chunk.len();
    }
    let mut chosen = None;
    ui.spacing_mut().item_spacing.y = 12.0;
    for lines in groups {
        chosen = group_card(app, ui, opening, lines).or(chosen);
    }
    match chosen {
        Some((l, true)) => {
            app.openings.due_queue.clear();
            app.drill(opening, l);
        }
        Some((l, false)) => app.learn(opening, l),
        None => {}
    }
}

/// Opening name and line, at the top of Learn and Drill.
fn line_heading(app: &App, ui: &mut Ui, opening: usize, line: usize) {
    let theme = app.save.theme;
    let p = theme.palette();
    let o = &app.openings.all[opening];
    ui.label(widgets::title(theme, &p, &o.name, 24.0));
    ui.label(RichText::new(format!("{}: {}", o.lines[line].group, o.lines[line].name)).color(p.accent));
    ui.add_space(8.0);
}

fn learn(app: &mut App, ui: &mut Ui, opening: usize, line: usize) {
    line_heading(app, ui, opening, line);
    let theme = app.save.theme;
    if widgets::button(ui, "Drill this line", theme, &theme.palette(), true) {
        app.drill(opening, line);
        return;
    }
    let o = &app.openings.all[opening];
    let l = &o.lines[line];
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
        let p = theme.palette();
        if widgets::icon_button(ui, Icon::Back, "Back", theme, &p) {
            app.game.back();
        }
        if widgets::icon_button(ui, Icon::Forward, "Forward", theme, &p) {
            app.learn_forward();
        }
    });
    if let Some(j) = jump {
        app.openings.learn_reply = None;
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
    free_play::analysis(app, ui, theme, &theme.palette());
}

fn drill(app: &mut App, ui: &mut Ui) {
    let OpeningView::Drill(d) = &app.openings.view else { return };
    let (opening, line) = (d.opening, d.line);
    let theme = app.save.theme;
    let p = theme.palette();
    line_heading(app, ui, opening, line);
    ui.label(RichText::new(&app.openings.message).strong().color(p.ink));
    ui.add_space(4.0);
    if app.openings.finished {
        ui.horizontal(|ui| {
            if widgets::button(ui, "Again", theme, &p, true) {
                app.drill(opening, line);
            }
            if !app.openings.due_queue.is_empty() && widgets::button(ui, "Next due line", theme, &p, false) {
                app.next_due();
            }
        });
    } else {
        ui.horizontal(|ui| {
            if widgets::button(ui, "Hint", theme, &p, true) {
                app.drill_help(1);
            }
            if widgets::button(ui, "Reveal", theme, &p, false) {
                app.drill_help(2);
            }
            if widgets::button(ui, "Undo", theme, &p, false) {
                app.drill_undo();
            }
        });
    }
}

/// Each view keeps its own scroll position.
pub fn scroll_id(app: &App) -> (u8, usize) {
    match &app.openings.view {
        OpeningView::List => (0, 0),
        OpeningView::Course { opening } => (1, *opening),
        OpeningView::Learn { opening, .. } => (2, *opening),
        OpeningView::Drill(d) => (3, d.opening),
    }
}

pub fn panel(app: &mut App, ui: &mut Ui) {
    let theme = app.save.theme;
    let p = theme.palette();
    let current = match &app.openings.view {
        OpeningView::Learn { opening, .. } => Some(*opening),
        OpeningView::Drill(d) => Some(d.opening),
        _ => None,
    };
    if let Some(n) = app.notice.clone() {
        ui.colored_label(egui::Color32::LIGHT_RED, n);
        if ui.small_button("Dismiss").clicked() {
            app.notice = None;
        }
    }
    let (mut all, mut back) = (false, false);
    ui.horizontal(|ui| {
        all = widgets::labelled_icon_button(ui, Icon::ArrowLeft, "All openings", theme, &p);
        back = current.is_some() && widgets::button(ui, "All lines", theme, &p, false);
    });
    ui.add_space(8.0);
    if all {
        app.all_openings();
    } else if back && let Some(o) = current {
        app.course(o);
    }
    match app.openings.view {
        OpeningView::List => {}
        OpeningView::Course { opening } => course(app, ui, opening),
        OpeningView::Learn { opening, line } => learn(app, ui, opening, line),
        OpeningView::Drill(_) => drill(app, ui),
    }
}
