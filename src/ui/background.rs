//! Theme backgrounds and the falling or rolling decorations.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2, emath::Rot2, epaint::Mesh, pos2, vec2};

use super::theme::{Theme, hex};
use crate::asset;

/// Vertical bands of a gradient, tilted by shifting the right-hand edge.
fn gradient(painter: &Painter, rect: Rect, stops: &[(f32, Color32)], tilt: f32) {
    let shift = rect.height() * tilt;
    let mut mesh = Mesh::default();
    for &(at, color) in stops {
        let y = rect.top() + rect.height() * at;
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(pos2(rect.left(), y + shift / 2.0), color);
        mesh.colored_vertex(pos2(rect.right(), y - shift / 2.0), color);
        if base >= 2 {
            mesh.add_triangle(base - 2, base - 1, base);
            mesh.add_triangle(base - 1, base, base + 1);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// An ellipse whose colour runs from `inner` at the centre to `outer` at the rim.
pub fn glow(painter: &Painter, centre: Pos2, radius: Vec2, inner: Color32, outer: Color32) {
    const STEPS: u32 = 48;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(centre, inner);
    for i in 0..=STEPS {
        let a = i as f32 / STEPS as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(centre + vec2(a.cos() * radius.x, a.sin() * radius.y), outer);
        if i > 0 {
            mesh.add_triangle(0, i, i + 1);
        }
    }
    painter.add(Shape::mesh(mesh));
}

fn at(rect: Rect, x: f32, y: f32) -> Pos2 {
    pos2(rect.left() + rect.width() * x, rect.top() + rect.height() * y)
}

pub fn draw(ui: &mut Ui, theme: Theme, menu_open: bool) {
    let rect = ui.max_rect();
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, theme.palette().bg);
    match theme {
        Theme::Default => {
            glow(&painter, at(rect, 0.2, 0.4), vec2(720.0, 560.0), hex(0x2a3a25ff), hex(0x2a3a2500));
            let size = 60.0;
            for row in 0..(rect.height() / size).ceil() as i32 {
                for col in 0..(rect.width() / size).ceil() as i32 {
                    if (row + col) % 2 == 0 {
                        let min = rect.min + vec2(col as f32 * size, row as f32 * size);
                        painter.rect_filled(Rect::from_min_size(min, Vec2::splat(size)), 0.0, hex(0xffffff05));
                    }
                }
            }
        }
        Theme::Anime => {
            let stops = [(-0.15, hex(0x140a2cff)), (0.55, hex(0x3a1a66ff)), (1.15, hex(0x9a3580ff))];
            gradient(&painter, rect, &stops, 0.25);
            let moon = at(rect, 0.24, 0.28);
            glow(&painter, moon, Vec2::splat(220.0), hex(0xff9ed066), hex(0xff9ed000));
            painter.circle_filled(moon, 80.0, hex(0xffe9f6ff));
            // Sun rays from below the window.
            let origin = at(rect, 0.5, 1.25);
            let reach = rect.width() + rect.height();
            for i in 0..30 {
                let a = i as f32 * 12.0_f32.to_radians();
                let ray = |a: f32| origin + vec2(a.cos(), a.sin()) * reach;
                painter.add(Shape::convex_polygon(
                    vec![origin, ray(a), ray(a + 4.0_f32.to_radians())],
                    hex(0xffffff0d),
                    Stroke::NONE,
                ));
            }
        }
        Theme::Football => {
            let mut x = rect.left();
            let mut dark = true;
            while x < rect.right() {
                let stripe = Rect::from_min_size(pos2(x, rect.top()), vec2(90.0, rect.height()));
                painter.rect_filled(stripe, 0.0, if dark { hex(0x0f5a24ff) } else { hex(0x116b2bff) });
                x += 90.0;
                dark = !dark;
            }
            let lines = Stroke::new(3.0, hex(0xffffff40));
            painter.rect_stroke(rect.shrink(18.0), 8.0, lines, egui::StrokeKind::Inside);
            painter.circle_stroke(rect.center(), 95.0, Stroke::new(3.0, hex(0xffffff30)));
        }
        Theme::Bleach => {
            // Cover the window, keeping the left side of the picture.
            let art = asset!("themes/bleach/wallpaper.jpg");
            if let Ok(egui::load::TexturePoll::Ready { texture }) = art.load_for_size(ui.ctx(), rect.size()) {
                let scale = (rect.width() / texture.size.x).max(rect.height() / texture.size.y);
                let size = texture.size * scale;
                let top = rect.center().y - size.y / 2.0;
                let place = Rect::from_min_size(pos2(rect.left(), top), size);
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                painter.image(texture.id, place, uv, Color32::WHITE);
            }
            if !menu_open {
                painter.rect_filled(rect, 0.0, hex(0x0b0d1066));
            }
        }
        Theme::Winter => {
            let stops = [(0.0, hex(0x06132aff)), (0.6, hex(0x123a60ff)), (1.0, hex(0x2b6a94ff))];
            gradient(&painter, rect, &stops, 0.0);
            let hills = Rect::from_min_max(pos2(rect.left(), rect.bottom() - rect.height() * 0.34), rect.max);
            asset!("themes/winter/hills.svg")
                .maintain_aspect_ratio(false)
                .fit_to_exact_size(hills.size())
                .paint_at(ui, hills);
        }
    }
}

/// A fixed pseudo-random number in 0..1 for each decoration.
fn noise(i: u32, salt: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B1) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    (x >> 8) as f32 / (1u32 << 24) as f32
}

/// Sakura, footballs or snow. `lite` removes all but half of the snow.
pub fn decorations(ui: &mut Ui, theme: Theme, lite: bool) {
    let (count, art) = match theme {
        Theme::Anime if !lite => (14, asset!("themes/anime/deco.svg")),
        Theme::Football if !lite => (14, asset!("themes/football/deco.svg")),
        Theme::Winter => (55, asset!("themes/winter/deco.svg")),
        _ => return,
    };
    let rect = ui.max_rect();
    let time = ui.input(|i| i.time) as f32;
    let snow = theme == Theme::Winter;
    for i in (0..count).filter(|i| !(lite && i % 2 == 1)) {
        let size = if snow { 7.0 + noise(i, 1) * 17.0 } else { 16.0 + noise(i, 1) * 20.0 };
        let period = if snow { 9.0 + noise(i, 2) * 10.0 } else { 10.0 + noise(i, 2) * 11.0 };
        let t = (time / period + noise(i, 3)).fract();
        let x = (i as f32 / count as f32 + noise(i, 4) * 0.05).fract();
        let (centre, turn) = match theme {
            Theme::Football => (at(rect, -0.12 + 1.24 * t, 0.97 - size / 2.0 / rect.height()), t * 4.0),
            Theme::Anime => (at(rect, x + 0.09 * t, -0.1 + 1.22 * t), t * 1.17),
            _ => {
                let sway = (t * std::f32::consts::TAU).sin() * 0.025;
                (at(rect, x + sway, -0.1 + 1.22 * t), t * 0.9)
            }
        };
        let opacity = if snow { 0.35 + noise(i, 5) * 0.55 } else { 0.75 };
        let place = Rect::from_center_size(centre, Vec2::splat(size));
        art.clone()
            .tint(Color32::WHITE.gamma_multiply(opacity))
            .rotate(Rot2::from_angle(turn * std::f32::consts::TAU).angle(), Vec2::splat(0.5))
            .paint_at(ui, place);
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
}
