//! Icons drawn with shapes, so that no font or emoji glyphs are needed.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, vec2};

#[derive(Clone, Copy)]
pub enum Icon {
    First,
    Back,
    Play,
    Pause,
    Forward,
    Last,
    ArrowLeft,
    ArrowRight,
    Check,
}

/// Draws `icon` around `c`, within about 16 by 16 points at a scale of 1.
pub fn paint(p: &Painter, c: Pos2, icon: Icon, color: Color32, scale: f32) {
    let pen = Stroke::new(2.6 * scale, color);
    let at = |(x, y): (f32, f32)| c + vec2(x, y) * scale;
    let line = |a, b| {
        p.line_segment([at(a), at(b)], pen);
    };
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
            let points = vec![at((-5.0, -8.0)), at((8.0, 0.0)), at((-5.0, 8.0))];
            p.add(Shape::convex_polygon(points, color, Stroke::NONE));
        }
        Icon::Pause => {
            for x in [-5.0, 5.0] {
                p.rect_filled(Rect::from_center_size(at((x, 0.0)), vec2(5.0, 16.0) * scale), 1.0, color);
            }
        }
        Icon::ArrowLeft => {
            line((-7.0, 0.0), (7.0, 0.0));
            line((-7.0, 0.0), (-1.0, -6.0));
            line((-7.0, 0.0), (-1.0, 6.0));
        }
        Icon::ArrowRight => {
            line((-7.0, 0.0), (7.0, 0.0));
            line((7.0, 0.0), (1.0, -6.0));
            line((7.0, 0.0), (1.0, 6.0));
        }
        Icon::Check => {
            line((-6.0, 0.0), (-2.0, 5.0));
            line((-2.0, 5.0), (7.0, -6.0));
        }
    }
}
